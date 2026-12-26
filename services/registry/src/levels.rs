//! El nivel de una cuenta, para la pasarela de este mismo equipo (`docs/06` §11.9).
//!
//! Los dos servicios no comparten base de datos ni código (I-5). La pasarela pregunta por
//! una llave de cuenta y un instante, y recibe solo un nivel, que ya es público: nunca
//! compromisos, códigos ni métodos.

use std::io;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::Registry;

/// La cuenta no tiene nivel en ese instante.
const NONE: u8 = 0;
/// No se pudo saber. No es lo mismo que no tener nivel.
const UNAVAILABLE: u8 = 0xff;
const MAX_CONNECTIONS: usize = 64;
/// Una conexión sin preguntas se cierra.
const IDLE: Duration = Duration::from_secs(60);

/// Contesta hasta que se cancela. Cada pregunta son 40 bytes: la llave de la cuenta (32) y
/// el instante en segundos Unix (8, el byte alto primero). La respuesta es un byte: de 1 a
/// 3 el nivel, 0 si no tiene, 255 si no se pudo saber.
///
/// # Errors
/// `PermissionDenied` si `listener` no es una dirección de este equipo: el canal no va
/// cifrado ni pide contraseña.
pub async fn serve_levels(registry: Arc<Registry>, listener: TcpListener) -> io::Result<()> {
    if !listener.local_addr()?.ip().is_loopback() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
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
        open.spawn(async move {
            let _place = place;
            // Si la conexión falla, quien pregunta ya lo sabe.
            let _ = answer(&registry, stream).await;
        });
    }
}

async fn answer(registry: &Registry, mut stream: TcpStream) -> io::Result<()> {
    loop {
        let mut account = [0u8; 32];
        tokio::time::timeout(IDLE, stream.read_exact(&mut account)).await??;
        let at = tokio::time::timeout(IDLE, stream.read_i64()).await??;
        let level = match registry.level(&account, at).await {
            Ok(level) => level.unwrap_or(NONE),
            Err(_) => UNAVAILABLE,
        };
        stream.write_all(&[level]).await?;
    }
}
