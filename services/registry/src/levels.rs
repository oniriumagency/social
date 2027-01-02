//! El nivel de una cuenta, para la pasarela de este mismo equipo (`docs/06` §11.9).
//!
//! Los dos servicios no comparten base de datos ni código (I-5). La pasarela pregunta por
//! una llave de cuenta y un instante, y recibe el nivel y, si las pide, las entradas de la lista
//! que lo demuestran, para que la app no tenga que creerle (ADR-065). Todo eso ya es público.
//! Nunca recibe compromisos ni métodos.
//!
//! Otro programa del equipo podría ocupar el puerto mientras este servicio está apagado.
//! Por eso cada arranque crea dos claves de un solo uso y las deja, con el puerto, en un
//! archivo que solo lee el usuario del servicio: la primera la dice la pasarela y la
//! segunda este servicio, solo a quien dijo la primera. Quien ocupe el puerto después oye
//! la primera, pero la segunda ya no se la da nadie.

use std::io;
use std::net::Ipv4Addr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use social_crypto::{SecretBytes, SecretKey32};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::private::replace_private;
use crate::{CurrentNode, Registry, RegistryError};

/// La lista no le da nivel a esa llave en ese instante.
const NONE: u8 = 0;
/// No se pudo saber, o la lista de este nodo puede estar atrasada. No es lo mismo que no
/// tener nivel.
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
pub async fn serve_levels(
    registry: Arc<Registry>,
    node: CurrentNode,
    file: &Path,
) -> io::Result<()> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let new_key = || SecretKey32::generate().map_err(|_| io::Error::other("sin aleatoriedad"));
    let keys = Arc::new(Keys {
        gateway: new_key()?,
        service: new_key()?,
    });
    // Puerto (2 bytes), clave de la pasarela (32) y clave del servicio (32).
    let port = listener.local_addr()?.port().to_be_bytes();
    let found = [&port[..], keys.gateway.expose(), keys.service.expose()].concat();
    replace_private(file, SecretBytes::new(found).expose())?;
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
        let node = node.clone();
        open.spawn(async move {
            let _place = place;
            // Si la conexión falla, quien pregunta ya lo sabe.
            let _ = answer(&registry, &node, &keys, stream).await;
        });
    }
}

async fn answer(
    registry: &Registry,
    node: &CurrentNode,
    keys: &Keys,
    mut stream: TcpStream,
) -> io::Result<()> {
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
        let with_proof = tokio::time::timeout(IDLE, stream.read_u8()).await?? != 0;
        let (level, proof) = level(registry, node, &account, at, with_proof)
            .await
            .unwrap_or((UNAVAILABLE, Vec::new()));
        let mut said = vec![level];
        if with_proof {
            let len = |n: usize| u32::try_from(n).map_err(io::Error::other);
            said.extend(len(proof.len())?.to_be_bytes());
            for entry in &proof {
                said.extend(len(entry.len())?.to_be_bytes());
                said.extend(entry);
            }
        }
        stream.write_all(&said).await?;
    }
}

/// Con una lista atrasada no se contesta: podría faltar que la cuenta cambió de llave, o la
/// entrada que le da el nivel.
async fn level(
    registry: &Registry,
    node: &CurrentNode,
    account: &[u8; 32],
    at: i64,
    with_proof: bool,
) -> Result<(u8, Vec<Vec<u8>>), RegistryError> {
    let fresh = node.borrow().as_ref().is_some_and(|node| node.is_fresh());
    if !fresh && !registry.is_only_witness().await? {
        return Ok((UNAVAILABLE, Vec::new()));
    }
    if with_proof {
        let found = registry.level_proof(account, at).await?;
        return Ok(found.unwrap_or((NONE, Vec::new())));
    }
    let level = registry.level(account, at).await?;
    Ok((level.unwrap_or(NONE), Vec::new()))
}
