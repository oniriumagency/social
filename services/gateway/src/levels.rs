//! El nivel de una cuenta según la lista pública (`docs/06` §11.9, F1-T28).
//!
//! Lo da el servicio de la lista de este mismo equipo. Para entregárselas a la app, da también
//! las entradas que lo demuestran (ADR-065), que ya son públicas: nunca compromisos ni métodos
//! (I-5). La pasarela no guarda nada de esto.

use std::io;
use std::net::Ipv4Addr;
use std::path::Path;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const TIMEOUT: Duration = Duration::from_secs(2);
/// Más tiempo por cada pregunta: el servicio las contesta una tras otra. Cada una tarda cerca de
/// 1 ms.
const TIMEOUT_PER_QUESTION: Duration = Duration::from_millis(20);
/// Puerto (2), clave de la pasarela (32) y clave del servicio (32).
const FILE_LEN: usize = 66;
/// Lo que demuestra un nivel, como mucho: la entrada de la cuenta y sus cambios de llave.
const MAX_PROOF_BYTES: usize = 256 * 1024;

/// Una cuenta y un instante.
pub type Question = ([u8; 32], i64);
/// El nivel, o `None` si la lista no le da ninguno, y las entradas que lo demuestran.
pub type Answer = (Option<u8>, Vec<Vec<u8>>);

/// Nivel de `account` en el instante `at`, o `None` si la lista no le da ninguno. `file` lo
/// escribe el servicio de la lista en cada arranque, así que se lee en cada pregunta.
///
/// # Errors
/// El servicio no contesta, no lo puede saber o no demuestra ser el que escribió `file`. No
/// significa que la cuenta no tenga nivel.
pub async fn level(file: &Path, account: &[u8; 32], at: i64) -> io::Result<Option<u8>> {
    let answers = ask(file, &[(*account, at)], false).await?;
    Ok(answers.first().and_then(|(level, _)| *level))
}

/// El nivel de cada cuenta en su instante, en el mismo orden, con lo que lo demuestra.
///
/// # Errors
/// Los de [`level`], si falla cualquiera.
pub async fn prove(file: &Path, questions: &[Question]) -> io::Result<Vec<Answer>> {
    ask(file, questions, true).await
}

async fn ask(file: &Path, questions: &[Question], with_proof: bool) -> io::Result<Vec<Answer>> {
    let found: [u8; FILE_LEN] = tokio::fs::read(file)
        .await?
        .try_into()
        .map_err(|_| io::ErrorKind::InvalidData)?;
    let port = u16::from_be_bytes([found[0], found[1]]);
    let (ours, theirs) = found[2..].split_at(32);
    let talk = async {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await?;
        let (mut read, mut write) = stream.split();
        let mut said = ours.to_vec();
        for (account, at) in questions {
            said.extend(account);
            said.extend(at.to_be_bytes());
            said.push(u8::from(with_proof));
        }
        let listen = async {
            let mut proof = [0u8; 32];
            read.read_exact(&mut proof).await?;
            if proof != theirs {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            let mut answers = Vec::with_capacity(questions.len());
            for _ in questions {
                let level = match read.read_u8().await? {
                    0 => None,
                    level @ 1..=3 => Some(level),
                    _ => return Err(io::ErrorKind::InvalidData.into()),
                };
                let entries = if with_proof {
                    read_entries(&mut read).await?
                } else {
                    Vec::new()
                };
                answers.push((level, entries));
            }
            Ok(answers)
        };
        // A la vez: si no, con muchas preguntas los dos podrían quedarse esperando a que el
        // otro lea.
        let ((), answers) = tokio::try_join!(async { write.write_all(&said).await }, listen)?;
        Ok(answers)
    };
    let questions = u32::try_from(questions.len()).unwrap_or(u32::MAX);
    let limit = TIMEOUT.saturating_add(TIMEOUT_PER_QUESTION.saturating_mul(questions));
    tokio::time::timeout(limit, talk).await?
}

async fn read_entries(read: &mut (impl AsyncReadExt + Unpin)) -> io::Result<Vec<Vec<u8>>> {
    let mut left = MAX_PROOF_BYTES;
    let mut entries = Vec::new();
    for _ in 0..read.read_u32().await? {
        let len = usize::try_from(read.read_u32().await?).map_err(io::Error::other)?;
        // Las vacías también gastan, para que la cuenta siempre termine.
        left = left
            .checked_sub(len.max(1))
            .ok_or(io::ErrorKind::InvalidData)?;
        let mut entry = vec![0; len];
        read.read_exact(&mut entry).await?;
        entries.push(entry);
    }
    Ok(entries)
}
