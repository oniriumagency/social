//! El programa del nodo (ADR-039): arranca juntos el administrador y el portero, vuelve a
//! abrir el portero si se cierra y dice cuál de los dos falla.
//!
//! Solo escribe en pantalla códigos y textos fijos: ninguna dirección, llave secreta ni
//! credencial (I-3, I-4, I-10).

mod health;
mod settings;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use health::Health;
use settings::{Invalid, Lookup, Net};
use social_core::{PARCEL_LEN, decode_key};
use social_crypto::SigningKey;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tokio::sync::watch;

use crate::node::{DEFAULT_TICK, Node, NodeConfig};
use crate::{
    CurrentNode, Genesis, Kept, MIGRATOR, Membership, Registry, RegistryError, private,
    serve_entrance, serve_levels,
};

const USAGE: &str = "\
uso:
  social-node
      enciende el nodo: la lista y el portero
  social-node status
      dice si está encendido y cuál de las dos partes falla
  social-node key
      muestra la llave pública de este nodo; si no tiene llave, la crea
  social-node emergency-request <salida> <llave pública del testigo nuevo> [número]
      prepara la petición para la llave de emergencia
  social-node apply-witnesses <archivo firmado>
      aplica un cambio de testigos firmado con la llave de emergencia
  social-node import-invites <carpeta de paquetes>
      guarda las invitaciones creadas con la llave de arranque";

const MAX_CONNECTIONS: u32 = 16;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// Cada cuánto se mira cómo está el nodo.
const WATCH: Duration = Duration::from_secs(1);
/// Cada cuánto se borran las invitaciones vencidas.
const CLEAN_EVERY: Duration = Duration::from_secs(3_600);
/// Cada cuánto se escribe aunque no cambie nada.
const WRITE_EVERY: i64 = 10;
/// Espera antes de volver a abrir el portero. Se dobla en cada fallo seguido.
const FIRST_WAIT: Duration = Duration::from_secs(1);
const LAST_WAIT: Duration = Duration::from_secs(60);
/// Si duró esto, el fallo siguiente empieza otra vez por la espera corta.
const STEADY: Duration = Duration::from_secs(60);

/// Por qué no se pudo hacer lo pedido.
enum Failure {
    Usage,
    Config(Invalid),
    File(io::Error),
    Database(&'static str),
    /// No se pudo abrir la entrada de la app.
    Entrance,
    Registry(RegistryError),
    /// Un archivo de la carpeta no es una invitación.
    Invite(String),
    /// El nodo está apagado o una mitad falla: ya se dijo.
    Unhealthy,
}

impl From<Invalid> for Failure {
    fn from(e: Invalid) -> Self {
        Self::Config(e)
    }
}

impl From<io::Error> for Failure {
    fn from(e: io::Error) -> Self {
        Self::File(e)
    }
}

impl From<RegistryError> for Failure {
    fn from(e: RegistryError) -> Self {
        Self::Registry(e)
    }
}

/// Ejecuta la orden de `args`, con la configuración que da `lookup`.
pub async fn run(args: &[String], lookup: impl Fn(&str) -> Option<String>) -> ExitCode {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        [] => serve(&lookup).await,
        ["status"] => status(&lookup),
        ["key"] => key(&lookup),
        ["emergency-request", out, witness] => request(&lookup, out, witness, None).await,
        ["emergency-request", out, witness, number] => {
            request(&lookup, out, witness, Some(number)).await
        }
        ["apply-witnesses", file] => apply(&lookup, file).await,
        ["import-invites", dir] => import_invites(&lookup, Path::new(dir)).await,
        _ => Err(Failure::Usage),
    };
    let Err(failure) = result else {
        return ExitCode::SUCCESS;
    };
    match failure {
        Failure::Usage => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
        Failure::Config(Invalid(name, expected)) => {
            eprintln!("E_CONFIG: {name} debe ser {expected}");
        }
        Failure::File(e) => eprintln!("E_FILE: {e}"),
        Failure::Database(code) => eprintln!("{code}: la base de datos de la lista no responde"),
        Failure::Entrance => eprintln!(
            "E_ENTRANCE: no se puede escuchar en SOCIAL_NODE_ENTRANCE; puede que otro programa use ese puerto"
        ),
        Failure::Registry(e) => eprintln!("{}", e.code()),
        Failure::Invite(name) => {
            eprintln!(
                "E_INVITE_FILE: «{name}» no es un paquete de invitación, o ya hay otro con ese nombre"
            );
        }
        Failure::Unhealthy => {}
    }
    ExitCode::FAILURE
}

fn say(text: &str) -> Result<(), Failure> {
    Ok(writeln!(io::stdout(), "{text}")?)
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .unwrap_or(0)
}

/// Los archivos de la carpeta privada.
struct Home(PathBuf);

impl Home {
    fn open(lookup: Lookup<'_>) -> Result<Self, Failure> {
        let dir = settings::dir(lookup)?;
        private::private_dir(&dir)?;
        Ok(Self(dir))
    }
    fn key(&self) -> io::Result<SigningKey> {
        private::node_key(&self.0.join("node-key"))
    }
    fn health(&self) -> PathBuf {
        self.0.join("status")
    }
    /// Lo lee la pasarela: es el valor de `SOCIAL_REGISTRY_LEVELS`.
    fn levels(&self) -> PathBuf {
        self.0.join("levels")
    }
}

fn status(lookup: Lookup<'_>) -> Result<(), Failure> {
    let file = settings::dir(lookup)?.join("status");
    let Some(health) = Health::read(&file, now()) else {
        say("El nodo está apagado.")?;
        return Err(Failure::Unhealthy);
    };
    say(&health.describe())?;
    if health.works() {
        Ok(())
    } else {
        Err(Failure::Unhealthy)
    }
}

fn key(lookup: Lookup<'_>) -> Result<(), Failure> {
    let key = Home::open(lookup)?.key()?;
    say(&hex::encode(key.verifying_key().to_bytes()))
}

async fn connect(lookup: Lookup<'_>) -> Result<PgPool, Failure> {
    let options = settings::database(lookup)?;
    // El error de `sqlx` podría llevar partes de la URL: solo se da el código.
    let pool = PgPoolOptions::new()
        .max_connections(MAX_CONNECTIONS)
        .acquire_timeout(CONNECT_TIMEOUT)
        .connect_with(options)
        .await
        .map_err(|_| Failure::Database("E_DB_CONNECT"))?;
    MIGRATOR
        .run(&pool)
        .await
        .map_err(|_| Failure::Database("E_DB_SCHEMA"))?;
    Ok(pool)
}

fn registry(pool: PgPool, genesis: Genesis, witness: Option<SigningKey>) -> Registry {
    Registry::new(pool, genesis, Arc::new(Membership), witness)
}

async fn request(
    lookup: Lookup<'_>,
    out: &str,
    witness: &str,
    number: Option<&str>,
) -> Result<(), Failure> {
    let witness = settings::key32(witness).ok_or(Failure::Usage)?;
    let number = number.map(str::parse::<i64>).transpose();
    let number = number.map_err(|_| Failure::Usage)?;
    let genesis = settings::network(lookup)?;
    let list = registry(connect(lookup).await?, genesis, None);
    let number = match number {
        Some(number) => number,
        None => list.witnesses().await?.0 + 1,
    };
    let raw = list.emergency_request(&[witness], number).await?;
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out)?
        .write_all(&raw)?;
    say("Petición lista. Fírmala sin conexión con «emergency-key firmar».")
}

async fn apply(lookup: Lookup<'_>, file: &str) -> Result<(), Failure> {
    let raw = std::fs::read(file)?;
    let genesis = settings::network(lookup)?;
    let list = registry(connect(lookup).await?, genesis, None);
    if list.apply_emergency(&raw, now()).await? {
        say("Testigos cambiados. Los demás nodos lo reciben al comparar su lista con este.")
    } else {
        say("Este cambio ya estaba aplicado.")
    }
}

/// Guarda los paquetes de `starter-key invitar`. No cuenta el tope de la entrada: así, aunque
/// alguien llene el buzón, el responsable puede seguir invitando. Vale repetirlo.
async fn import_invites(lookup: Lookup<'_>, dir: &Path) -> Result<(), Failure> {
    let mut files = std::fs::read_dir(dir)?.collect::<io::Result<Vec<_>>>()?;
    files.retain(|f| f.path().extension().is_some_and(|e| e == "invite"));
    if files.is_empty() {
        return Err(Failure::Invite("*.invite".to_owned()));
    }
    let genesis = settings::network(lookup)?;
    let list = registry(connect(lookup).await?, genesis, None);
    for file in &files {
        let path = file.path();
        let bad = || Failure::Invite(file.file_name().to_string_lossy().into_owned());
        let name = path.file_stem().and_then(|n| n.to_str()).ok_or_else(bad)?;
        let name = decode_key(name).map_err(|_| bad())?;
        // El tamaño se mira antes de leer: podría ser cualquier cosa.
        if usize::try_from(file.metadata()?.len()) != Ok(PARCEL_LEN) {
            return Err(bad());
        }
        let parcel = std::fs::read(&path)?;
        if list.keep_parcel(&name, &parcel, now(), None).await? != Kept::Stored {
            return Err(bad());
        }
    }
    say(&format!(
        "Invitaciones guardadas: {}. Ya se pueden usar los códigos.",
        files.len()
    ))
}

/// Borra las invitaciones vencidas mientras el nodo está encendido.
async fn clean(list: &Registry, cleaned: &AtomicBool) {
    let mut every = tokio::time::interval(CLEAN_EVERY);
    loop {
        every.tick().await;
        // Si falla, se intenta en la vuelta siguiente, y mientras tanto `status` lo dice.
        let result = list.drop_old_parcels(now()).await;
        cleaned.store(result.is_ok(), Ordering::Relaxed);
        if let Err(e) = result {
            eprintln!("{}: no se borraron las invitaciones vencidas", e.code());
        }
    }
}

async fn serve(lookup: Lookup<'_>) -> Result<(), Failure> {
    let net = settings::net(lookup)?;
    let entrance = settings::entrance(lookup)?;
    let genesis = settings::network(lookup)?;
    let home = Home::open(lookup)?;
    let _lock = private::lock(&home.0.join("lock"))?;
    let key = home.key()?;
    let list = Arc::new(registry(connect(lookup).await?, genesis, Some(copy(&key))));
    let (levels, health) = (home.levels(), home.health());
    let entrance = match entrance {
        Some(addr) => Some(
            TcpListener::bind(addr)
                .await
                .map_err(|_| Failure::Entrance)?,
        ),
        None => None,
    };
    let (current, node) = watch::channel(None);
    let cleaned = AtomicBool::new(true);
    say("Nodo encendido. Para ver cómo está: social-node status")?;
    let result = tokio::select! {
        result = serve_levels(Arc::clone(&list), node.clone(), &levels) => result,
        result = open_entrance(entrance, Arc::clone(&list), node) => result,
        () = clean(&list, &cleaned) => Ok(()),
        () = keep_open(&list, &net, &key, (&health, &cleaned), &current) => Ok(()),
        () = stop_signal() => Ok(()),
    };
    // Apagado desde ya, sin esperar a que caduque.
    let _ = std::fs::remove_file(&health);
    Ok(result?)
}

async fn open_entrance(
    listener: Option<TcpListener>,
    list: Arc<Registry>,
    node: CurrentNode,
) -> io::Result<()> {
    match listener {
        Some(listener) => serve_entrance(listener, list, node, Arc::new(now)).await,
        None => std::future::pending().await,
    }
}

/// `SigningKey` no se clona, para que cada copia se vea.
fn copy(key: &SigningKey) -> SigningKey {
    SigningKey::from_seed(&key.to_seed())
}

/// Mantiene abierto el portero y deja escrito cómo está el nodo.
async fn keep_open(
    list: &Arc<Registry>,
    net: &Net,
    key: &SigningKey,
    (file, cleaned): (&Path, &AtomicBool),
    current: &watch::Sender<Option<Arc<Node>>>,
) {
    let mut wait = FIRST_WAIT;
    let mut last = (Health::default(), i64::MIN);
    loop {
        let config = NodeConfig {
            door: net.door.clone(),
            key: copy(key),
            listen: net.listen.clone(),
            max_incoming: net.max_incoming,
            known: net.known.clone(),
            tick: DEFAULT_TICK,
        };
        let opened = Instant::now();
        match Node::start(Arc::clone(list), config, Arc::new(now)).await {
            Ok(node) => {
                let node = Arc::new(node);
                current.send_replace(Some(Arc::clone(&node)));
                loop {
                    let status = node.status();
                    let health = Health {
                        list: list.witnesses().await.is_ok(),
                        clean: cleaned.load(Ordering::Relaxed),
                        door: status.door,
                        listening: status.listening || net.listen.is_empty(),
                        nodes: status.nodes,
                        synced: status.synced,
                    };
                    note(file, health, &mut last);
                    if !status.door {
                        eprintln!("E_DOOR_CLOSED: el portero se cerró; se vuelve a abrir");
                        break;
                    }
                    tokio::time::sleep(WATCH).await;
                }
                current.send_replace(None);
            }
            Err(e) => eprintln!("{}: el portero no arranca; se vuelve a intentar", e.code()),
        }
        if opened.elapsed() >= STEADY {
            wait = FIRST_WAIT;
        }
        let again = Instant::now() + wait;
        while Instant::now() < again {
            let health = Health {
                list: list.witnesses().await.is_ok(),
                clean: cleaned.load(Ordering::Relaxed),
                ..Health::default()
            };
            note(file, health, &mut last);
            tokio::time::sleep(WATCH).await;
        }
        wait = (wait * 2).min(LAST_WAIT);
    }
}

/// Si no se puede escribir, se intenta en la vuelta siguiente: en Windows falla mientras otro
/// programa lee el archivo.
fn note(file: &Path, health: Health, last: &mut (Health, i64)) {
    let at = now();
    let due = last.0 != health || at.saturating_sub(last.1) >= WRITE_EVERY;
    if due && private::replace_private(file, &health.to_bytes(at)).is_ok() {
        *last = (health, at);
    }
}

async fn stop_signal() {
    let interrupt = async {
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut terminate) = signal(SignalKind::terminate()) {
            tokio::select! {
                () = interrupt => {}
                _ = terminate.recv() => {}
            }
            return;
        }
    }
    interrupt.await;
}
