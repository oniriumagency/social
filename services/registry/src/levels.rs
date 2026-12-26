//! El nivel de una cuenta, para la pasarela de este mismo equipo (`docs/06` §11.9).
//!
//! Los dos servicios no comparten base de datos ni código (I-5). La pasarela pregunta por
//! una llave de cuenta y un instante, y recibe solo un nivel, que ya es público: nunca
//! compromisos, códigos ni métodos.
//!
//! Otro programa del equipo podría ocupar el puerto mientras este servicio está apagado.
//! Por eso cada arranque crea dos claves de un solo uso y las deja, con el puerto, en un
//! archivo que solo lee el usuario del servicio: la primera la dice la pasarela y la
//! segunda este servicio, solo a quien dijo la primera. Quien ocupe el puerto después oye
//! la primera, pero la segunda ya no se la da nadie.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::net::Ipv4Addr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use social_crypto::SecretKey32;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::Registry;

/// La lista conoce la llave y no le da nivel en ese instante.
const NONE: u8 = 0;
/// La lista no conoce la llave.
const UNKNOWN: u8 = 0xfe;
/// No se pudo saber. No es lo mismo que no tener nivel.
const UNAVAILABLE: u8 = 0xff;
const MAX_CONNECTIONS: usize = 64;
/// Quien no dice la clave enseguida no ocupa un lugar.
const GREETING: Duration = Duration::from_secs(2);
/// Una conexión sin preguntas se cierra.
const IDLE: Duration = Duration::from_secs(60);

struct Keys {
    gateway: SecretKey32,
    service: SecretKey32,
}

/// Escucha en un puerto libre de este equipo, deja en `file` cómo llegar y contesta hasta
/// que se cancela. La carpeta de `file` debe ser privada del usuario que corre los dos
/// servicios.
///
/// # Errors
/// No se pudo abrir el puerto, crear las claves o escribir `file`.
pub async fn serve_levels(registry: Arc<Registry>, file: &Path) -> io::Result<()> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let new_key = || SecretKey32::generate().map_err(|_| io::Error::other("sin aleatoriedad"));
    let keys = Arc::new(Keys {
        gateway: new_key()?,
        service: new_key()?,
    });
    write_private(file, listener.local_addr()?.port(), &keys)?;
    let places = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    let mut open = JoinSet::new();
    loop {
        let Ok(place) = Arc::clone(&places).acquire_owned().await else {
            return Ok(());
        };
        let stream = match listener.accept().await {
            Ok((stream, _)) => stream,
            // Pasa si se agotan los descriptores: se reintenta sin ocupar el procesador.
            Err(_) => {
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }
        };
        while open.try_join_next().is_some() {}
        let registry = Arc::clone(&registry);
        let keys = Arc::clone(&keys);
        open.spawn(async move {
            let _place = place;
            // Si la conexión falla, quien pregunta ya lo sabe.
            let _ = answer(&registry, &keys, stream).await;
        });
    }
}

/// Puerto (2 bytes), clave de la pasarela (32) y clave del servicio (32). Se escribe aparte
/// y se cambia de nombre, para que nadie lo lea a medias.
fn write_private(file: &Path, port: u16, keys: &Keys) -> io::Result<()> {
    let mut name = file.as_os_str().to_owned();
    name.push(".new");
    let new = Path::new(&name);
    match fs::remove_file(new) {
        Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(err),
        _ => {}
    }
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut out = options.open(new)?;
    out.write_all(&port.to_be_bytes())?;
    out.write_all(keys.gateway.expose())?;
    out.write_all(keys.service.expose())?;
    drop(out);
    fs::rename(new, file)
}

async fn answer(registry: &Registry, keys: &Keys, mut stream: TcpStream) -> io::Result<()> {
    let mut said = [0u8; 32];
    tokio::time::timeout(GREETING, stream.read_exact(&mut said)).await??;
    // La comparación de `SecretKey32` es en tiempo constante.
    if SecretKey32::from_bytes(said) != keys.gateway {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    stream.write_all(keys.service.expose()).await?;
    loop {
        let mut account = [0u8; 32];
        tokio::time::timeout(IDLE, stream.read_exact(&mut account)).await??;
        let at = tokio::time::timeout(IDLE, stream.read_i64()).await??;
        let level = match registry.known_level(&account, at).await {
            Ok(Some(level)) => level.unwrap_or(NONE),
            Ok(None) => UNKNOWN,
            Err(_) => UNAVAILABLE,
        };
        stream.write_all(&[level]).await?;
    }
}
