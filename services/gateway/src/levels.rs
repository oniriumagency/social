//! El nivel de una cuenta según la lista pública (`docs/06` §11.9, F1-T28).
//!
//! Lo da el servicio de la lista de este mismo equipo. La pasarela solo recibe un número:
//! nunca compromisos, códigos ni métodos (I-5).

use std::io;
use std::net::SocketAddr;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const TIMEOUT: Duration = Duration::from_secs(2);

/// Nivel de `account` en el instante `at`. `None` si no tiene.
///
/// # Errors
/// El servicio no contesta o no lo puede saber. No significa que no tenga nivel.
pub async fn level(service: SocketAddr, account: &[u8; 32], at: i64) -> io::Result<Option<u8>> {
    let ask = async {
        let mut stream = TcpStream::connect(service).await?;
        let mut question = [0u8; 40];
        question[..32].copy_from_slice(account);
        question[32..].copy_from_slice(&at.to_be_bytes());
        stream.write_all(&question).await?;
        stream.read_u8().await
    };
    match tokio::time::timeout(TIMEOUT, ask).await?? {
        0 => Ok(None),
        level @ 1..=3 => Ok(Some(level)),
        _ => Err(io::ErrorKind::InvalidData.into()),
    }
}
