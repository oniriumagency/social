//! El nivel que se le da a la pasarela.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use common::*;
use social_core::list::{ACCOUNT_VALIDITY, LEVEL_VALIDITY};
use social_registry::{Registry, serve_levels};
use sqlx::PgPool;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// Carpeta propia de cada prueba.
fn private_file(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("levels-{test}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("levels")
}

/// Arranca el servicio y devuelve lo que dejó escrito.
async fn start(list: Arc<Registry>, file: &Path) -> (tokio::task::JoinHandle<()>, Vec<u8>) {
    let before = std::fs::read(file).ok();
    let path = file.to_owned();
    let task = tokio::spawn(async move { serve_levels(list, &path).await.unwrap() });
    for _ in 0..200 {
        match std::fs::read(file) {
            Ok(now) if Some(&now) != before.as_ref() => return (task, now),
            _ => tokio::time::sleep(Duration::from_millis(20)).await,
        }
    }
    panic!("el servicio no escribió su archivo");
}

async fn connect(file: &[u8]) -> TcpStream {
    let port = u16::from_be_bytes([file[0], file[1]]);
    TcpStream::connect(("127.0.0.1", port)).await.unwrap()
}

async fn ask(stream: &mut TcpStream, account: u32, at: i64) -> u8 {
    let question = [&pk(account)[..], &at.to_be_bytes()].concat();
    stream.write_all(&question).await.unwrap();
    stream.read_u8().await.unwrap()
}

#[sqlx::test]
async fn the_gateway_learns_the_level_and_nothing_else(pool: PgPool) {
    let list = Arc::new(node(&pool, WITNESS));
    let (_, cuts, now) = populate(&list, 20, T0).await;
    let entry = alice(cuts[1], now);
    accept(&list, &account(&entry), now).await;
    let (_task, file) = start(list, &private_file("level")).await;
    assert_eq!(file.len(), 66);

    let mut stream = connect(&file).await;
    stream.write_all(&file[2..34]).await.unwrap();
    let mut proof = [0u8; 32];
    stream.read_exact(&mut proof).await.unwrap();
    assert_eq!(proof, file[34..]);
    let from = entry.valid_from;
    // La conoce, pero en ese instante no tiene nivel.
    assert_eq!(ask(&mut stream, ALICE, from - 1).await, 0);
    assert_eq!(ask(&mut stream, ALICE, from).await, 2);
    assert_eq!(ask(&mut stream, ALICE, from + LEVEL_VALIDITY).await, 1);
    assert_eq!(ask(&mut stream, ALICE, from + ACCOUNT_VALIDITY).await, 0);
    // No la conoce.
    assert_eq!(ask(&mut stream, BOB, from).await, 254);
    // «No sé» no es «no tiene».
    pool.close().await;
    assert_eq!(ask(&mut stream, ALICE, from).await, 255);
}

/// Sin la clave no se obtiene nada, y las claves de un arranque no sirven en el siguiente:
/// quien ocupe el puerto después no puede hacerse pasar por la lista.
#[sqlx::test]
async fn only_who_can_read_the_file_is_answered(pool: PgPool) {
    let path = private_file("keys");
    let list = Arc::new(node(&pool, WITNESS));
    let (task, first) = start(Arc::clone(&list), &path).await;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    task.abort();
    let _ = task.await;

    let (_task, second) = start(list, &path).await;
    assert_ne!(first[2..34], second[2..34]);
    assert_ne!(first[34..], second[34..]);
    let mut stream = connect(&second).await;
    stream.write_all(&first[2..34]).await.unwrap();
    let mut heard = Vec::new();
    // Se cierra sin decir nada.
    let _ = stream.read_to_end(&mut heard).await;
    assert!(heard.is_empty());
}
