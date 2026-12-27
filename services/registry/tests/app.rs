//! El programa del nodo, encendido de verdad.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use common::*;
use sqlx::ConnectOptions;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};

struct Home {
    dir: PathBuf,
    vars: Vec<(&'static str, String)>,
}

impl Home {
    fn new(test: &str, options: &PgConnectOptions) -> Self {
        let base = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("node-{test}"));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let network = base.join("network.json");
        let keys = format!(
            r#"{{"invite_root_key":"{}","emergency_key":"{}","witnesses":["{}"]}}"#,
            hex::encode(pk(ROOT)),
            hex::encode(pk(EMERGENCY)),
            hex::encode(pk(WITNESS))
        );
        std::fs::write(&network, keys).unwrap();
        let dir = base.join("home");
        let vars = vec![
            ("SOCIAL_NODE_DIR", dir.to_str().unwrap().to_owned()),
            ("SOCIAL_NODE_NETWORK", network.to_str().unwrap().to_owned()),
            (
                "SOCIAL_REGISTRY_DATABASE_URL",
                options.to_url_lossy().to_string(),
            ),
            ("SOCIAL_NODE_LISTEN", free_addr().to_string()),
        ];
        Self { dir, vars }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_social-node"));
        command.args(args).stdin(Stdio::null());
        for (name, value) in &self.vars {
            command.env(name, value);
        }
        command
    }

    fn run(&self, args: &[&str]) -> (bool, String) {
        let Output {
            status,
            stdout,
            stderr,
        } = self.command(args).output().unwrap();
        (
            status.success(),
            String::from_utf8([stdout, stderr].concat()).unwrap(),
        )
    }

    fn start(&self) -> Running {
        Running(self.command(&[]).spawn().unwrap())
    }

    async fn until(&self, what: &str, ready: impl Fn(bool, &str) -> bool) {
        let limit = Instant::now() + Duration::from_secs(40);
        loop {
            let (ok, text) = self.run(&["status"]);
            if ready(ok, &text) {
                return;
            }
            assert!(Instant::now() < limit, "no ocurrió: {what}\n{text}");
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }
}

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[sqlx::test]
async fn it_starts_as_one_and_says_how_it_is(_: PgPoolOptions, options: PgConnectOptions) {
    let mut home = Home::new("one", &options);
    home.vars
        .push(("SOCIAL_NODE_DOOR", door().to_str().unwrap().to_owned()));
    let entrance = free_addr();
    home.vars
        .push(("SOCIAL_NODE_ENTRANCE", entrance.to_string()));
    let (ok, text) = home.run(&["status"]);
    assert!(!ok && text.contains("apagado"));

    let node = home.start();
    home.until("encendido", |ok, _| ok).await;
    // La app ya puede entrar.
    assert!(std::net::TcpStream::connect(entrance).is_ok());
    // La pasarela ya tiene cómo preguntar, y otro nodo no puede usar la misma carpeta.
    assert_eq!(std::fs::read(home.dir.join("levels")).unwrap().len(), 66);
    let (ok, text) = home.run(&[]);
    assert!(!ok && text.contains("ya hay un nodo encendido"), "{text}");
    drop(node);

    // La llave es la misma la próxima vez, y es pública la que se muestra.
    let (_, public) = home.run(&["key"]);
    assert_eq!(home.run(&["key"]).1, public);
    let secret = std::fs::read_to_string(home.dir.join("node-key")).unwrap();
    assert!(public.trim().len() == 64 && public.trim() != secret);
}

/// Sin portero, el nodo sigue encendido, dice cuál de los dos falla y lo sigue intentando.
#[sqlx::test]
async fn it_says_that_the_door_fails(_: PgPoolOptions, options: PgConnectOptions) {
    let mut home = Home::new("door", &options);
    let missing = home.dir.with_file_name("no-existe");
    home.vars
        .push(("SOCIAL_NODE_DOOR", missing.to_str().unwrap().to_owned()));
    let _node = home.start();
    home.until("fallo del portero", |ok, text| {
        !ok && text.contains("la lista): funciona") && text.contains("la red):         FALLA")
    })
    .await;
}

/// Se mata el portero y vuelve a abrirse solo.
#[cfg(target_os = "linux")]
#[sqlx::test]
async fn it_opens_the_door_again(_: PgPoolOptions, options: PgConnectOptions) {
    let mut home = Home::new("again", &options);
    // Una copia propia, para encontrar el proceso por su archivo.
    let copy = home.dir.with_file_name("portero");
    std::fs::copy(door(), &copy).unwrap();
    home.vars
        .push(("SOCIAL_NODE_DOOR", copy.to_str().unwrap().to_owned()));
    let find = || {
        std::fs::read_dir("/proc").unwrap().flatten().find_map(|p| {
            let same = std::fs::read_link(p.path().join("exe")).ok()? == copy;
            same.then(|| p.file_name().into_string().unwrap())
        })
    };
    let mut node = home.start();
    home.until("encendido", |ok, _| ok).await;
    let first = find().unwrap();
    assert!(Command::new("kill").arg(&first).status().unwrap().success());
    home.until("fallo", |ok, text| !ok && text.contains("FALLA"))
        .await;
    home.until("de nuevo", |ok, _| ok).await;
    assert_ne!(find().unwrap(), first);

    // Al apagarlo como lo hace el sistema se cierran los dos, y se sabe en seguida.
    let id = node.0.id().to_string();
    assert!(Command::new("kill").arg(&id).status().unwrap().success());
    assert!(node.0.wait().unwrap().success());
    assert!(home.run(&["status"]).1.contains("apagado"));
    home.until("portero cerrado", |_, _| find().is_none()).await;
}

#[sqlx::test]
async fn it_prepares_an_emergency_request(_: PgPoolOptions, options: PgConnectOptions) {
    let home = Home::new("emergency", &options);
    let base = home.dir.parent().unwrap();
    let out = base.join("peticion");
    let signed = base.join("firmada");
    let args = ["emergency-request", out.to_str().unwrap()];
    let witness = hex::encode(pk(NEW_WITNESS));
    let (ok, text) = home.run(&[args[0], args[1], &witness]);
    assert!(ok, "{text}");
    let request = emergency_key::read_request(&std::fs::read(&out).unwrap()).unwrap();
    assert_eq!(request.set.number, 2);
    assert_eq!(request.set.witnesses, vec![pk(NEW_WITNESS)]);
    // No escribe encima.
    assert!(!home.run(&[args[0], args[1], &witness]).0);
    std::fs::write(
        &signed,
        emergency_key::sign(&request, &key(EMERGENCY)).unwrap(),
    )
    .unwrap();
    let apply = ["apply-witnesses", signed.to_str().unwrap()];
    let (ok, text) = home.run(&apply);
    assert!(ok && text.contains("Testigos cambiados"), "{text}");
    let (ok, text) = home.run(&apply);
    assert!(ok && text.contains("ya estaba"), "{text}");
}

#[sqlx::test]
async fn it_refuses_a_bad_setup_without_repeating_it(_: PgPoolOptions, options: PgConnectOptions) {
    let mut home = Home::new("setup", &options);
    home.vars
        .push(("SOCIAL_NODE_KNOWN", "nodo-de-ana".to_owned()));
    let (ok, text) = home.run(&[]);
    assert!(
        !ok && text.contains("E_CONFIG: SOCIAL_NODE_KNOWN"),
        "{text}"
    );
    assert!(!text.contains("nodo-de-ana"));
    home.vars.pop();
    home.vars.push((
        "SOCIAL_REGISTRY_DATABASE_URL",
        "postgres://ana:clave-secreta@127.0.0.1:1/x".to_owned(),
    ));
    let (ok, text) = home.run(&[]);
    assert!(!ok && text.contains("E_DB_CONNECT"), "{text}");
    assert!(!text.contains("clave-secreta"));

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let open = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(&home.dir, open).unwrap();
        let (ok, text) = home.run(&["key"]);
        assert!(!ok && text.contains("otros usuarios"), "{text}");
    }
}

/// Los paquetes de `starter-key` se guardan con el nodo apagado o encendido.
#[sqlx::test]
async fn it_keeps_the_first_invitations(pool: PgPoolOptions, options: PgConnectOptions) {
    let home = Home::new("invites", &options);
    let parcels = home.dir.with_file_name("paquetes");
    std::fs::create_dir(&parcels).unwrap();
    let import = ["import-invites", parcels.to_str().unwrap()];
    let (ok, text) = home.run(&import);
    assert!(!ok && text.contains("E_INVITE_FILE"), "{text}");

    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let now = i64::try_from(now.unwrap().as_secs()).unwrap();
    let offers: Vec<_> = (0..3)
        .map(|_| social_core::offer_from_root(&key(ROOT), now, None).unwrap())
        .collect();
    for offer in &offers {
        let name = hex::encode(offer.code.box_id().unwrap());
        std::fs::write(parcels.join(format!("{name}.invite")), &offer.parcel).unwrap();
    }
    // Repetirlo no cambia nada.
    for _ in 0..2 {
        let (ok, text) = home.run(&import);
        assert!(ok && text.contains("guardadas: 3"), "{text}");
    }
    let list = node(&pool.connect_with(options).await.unwrap(), WITNESS);
    for offer in &offers {
        let name = offer.code.box_id().unwrap();
        assert_eq!(
            list.parcel(&name, now).await.unwrap().unwrap(),
            offer.parcel
        );
    }

    std::fs::write(parcels.join("otra.invite"), b"x").unwrap();
    let (ok, text) = home.run(&import);
    assert!(!ok && text.contains("«otra.invite»"), "{text}");
}
