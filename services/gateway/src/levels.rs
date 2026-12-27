//! El nivel de una cuenta según la lista pública (`docs/06` §11.9, F1-T28).
//!
//! Lo da el servicio de la lista de este mismo equipo. La pasarela solo recibe un número:
//! nunca compromisos, códigos ni métodos (I-5).

use std::io;
use std::net::Ipv4Addr;
use std::path::Path;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const TIMEOUT: Duration = Duration::from_secs(2);
/// Puerto (2), clave de la pasarela (32) y clave del servicio (32).
const FILE_LEN: usize = 66;

/// Nivel de `account` en el instante `at`, o `None` si la lista no le da ninguno. `file` lo escribe el servicio de la lista en
/// cada arranque, así que se lee en cada pregunta.
///
/// # Errors
/// El servicio no contesta, no lo puede saber o no demuestra ser el que escribió `file`. No
/// significa que la cuenta no tenga nivel.
pub async fn level(file: &Path, account: &[u8; 32], at: i64) -> io::Result<Option<u8>> {
    let found: [u8; FILE_LEN] = tokio::fs::read(file)
        .await?
        .try_into()
        .map_err(|_| io::ErrorKind::InvalidData)?;
    let port = u16::from_be_bytes([found[0], found[1]]);
    let (ours, theirs) = found[2..].split_at(32);
    let ask = async {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await?;
        let question = [ours, account, &at.to_be_bytes()].concat();
        stream.write_all(&question).await?;
        let mut proof = [0u8; 32];
        stream.read_exact(&mut proof).await?;
        if proof != theirs {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        stream.read_u8().await
    };
    match tokio::time::timeout(TIMEOUT, ask).await?? {
        0 => Ok(None),
        level @ 1..=3 => Ok(Some(level)),
        _ => Err(io::ErrorKind::InvalidData.into()),
    }
}
