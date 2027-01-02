//! El nivel que se le da a la pasarela.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use common::*;
use social_core::list::{ACCOUNT_VALIDITY, LEVEL_VALIDITY};
use social_registry::node::{Clock, KnownNode, Node, NodeConfig};
use social_registry::{CurrentNode, Registry, serve_levels};
use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::watch;

/// Carpeta propia de cada prueba.
fn private_file(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("levels-{test}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("levels")
}

/// Arranca el servicio y devuelve lo que dejó escrito.
async fn start(
    list: Arc<Registry>,
    node: CurrentNode,
    file: &Path,
) -> (tokio::task::JoinHandle<()>, Vec<u8>) {
    let before = std::fs::read(file).ok();
    let path = file.to_owned();
    let task = tokio::spawn(async move { serve_levels(list, node, &path).await.unwrap() });
    for _ in 0..200 {
        match std::fs::read(file) {
            Ok(now) if Some(&now) != before.as_ref() => return (task, now),
            _ => tokio::time::sleep(Duration::from_millis(20)).await,
        }
    }
    panic!("el servicio no escribió su archivo");
}

/// Sin portero: el testigo único contesta igual.
fn closed() -> CurrentNode {
    watch::channel(None).1
}

async fn connect(file: &[u8]) -> TcpStream {
    let port = u16::from_be_bytes([file[0], file[1]]);
    TcpStream::connect(("127.0.0.1", port)).await.unwrap()
}

async fn ask(stream: &mut TcpStream, account: u32, at: i64) -> u8 {
    let question = [&pk(account)[..], &at.to_be_bytes(), &[0]].concat();
    stream.write_all(&question).await.unwrap();
    stream.read_u8().await.unwrap()
}

/// El nivel y las entradas que lo demuestran.
async fn ask_proof(stream: &mut TcpStream, account: u32, at: i64) -> (u8, Vec<Vec<u8>>) {
    let question = [&pk(account)[..], &at.to_be_bytes(), &[1]].concat();
    stream.write_all(&question).await.unwrap();
    let level = stream.read_u8().await.unwrap();
    let mut entries = Vec::new();
    for _ in 0..stream.read_u32().await.unwrap() {
        let mut entry = vec![0; stream.read_u32().await.unwrap() as usize];
        stream.read_exact(&mut entry).await.unwrap();
        entries.push(entry);
    }
    (level, entries)
}

#[sqlx::test]
async fn the_gateway_learns_the_level_and_nothing_else(pool: PgPool) {
    let list = Arc::new(node(&pool, WITNESS));
    let (_, cuts, now) = populate(&list, 20, T0).await;
    let entry = alice(cuts[1], now);
    accept(&list, &account(&entry), now).await;
    let (_task, file) = start(list, closed(), &private_file("level")).await;
    assert_eq!(file.len(), 66);

    let mut stream = connect(&file).await;
    stream.write_all(&file[2..34]).await.unwrap();
    let mut proof = [0u8; 32];
    stream.read_exact(&mut proof).await.unwrap();
    assert_eq!(proof, file[34..]);
    let from = entry.valid_from;
    // Antes de su hora todavía no tiene nivel.
    assert_eq!(ask(&mut stream, ALICE, from - 1).await, 0);
    assert_eq!(ask(&mut stream, ALICE, from).await, 2);
    assert_eq!(ask(&mut stream, ALICE, from + LEVEL_VALIDITY).await, 1);
    assert_eq!(ask(&mut stream, ALICE, from + ACCOUNT_VALIDITY).await, 0);
    // No la conoce.
    assert_eq!(ask(&mut stream, BOB, from).await, 0);

    // Las entradas bastan para que otro llegue al mismo nivel, y van sin la prueba.
    let (level, entries) = ask_proof(&mut stream, ALICE, from).await;
    assert_eq!((level, entries.len()), (2, 1));
    assert!(!String::from_utf8_lossy(&entries[0]).contains("\"proof\""));
    assert_eq!(proven(&entries, ALICE, from), Some(2));
    assert_eq!(ask_proof(&mut stream, BOB, from).await, (0, vec![]));

    // «No sé» no es «no tiene».
    pool.close().await;
    assert_eq!(ask_proof(&mut stream, ALICE, from).await, (255, vec![]));
    assert_eq!(ask(&mut stream, ALICE, from).await, 255);
}

/// Sin la clave no se obtiene nada, y las claves de un arranque no sirven en el siguiente:
/// quien ocupe el puerto después no puede hacerse pasar por la lista.
#[sqlx::test]
async fn only_who_can_read_the_file_is_answered(pool: PgPool) {
    let path = private_file("keys");
    let list = Arc::new(node(&pool, WITNESS));
    let (task, first) = start(Arc::clone(&list), closed(), &path).await;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    task.abort();
    let _ = task.await;

    let (_task, second) = start(list, closed(), &path).await;
    assert_ne!(first[2..34], second[2..34]);
    assert_ne!(first[34..], second[34..]);
    let mut stream = connect(&second).await;
    stream.write_all(&first[2..34]).await.unwrap();
    let mut heard = Vec::new();
    // Se cierra sin decir nada.
    let _ = stream.read_to_end(&mut heard).await;
    assert!(heard.is_empty());
}

/// Un nodo que no se ha puesto al día no contesta con lo que tenga: podría faltarle algo.
#[sqlx::test]
async fn a_node_left_behind_does_not_guess(_: PgPoolOptions, options: PgConnectOptions) {
    let witness = Arc::new(peer(&options, "a", WITNESS).await);
    let list = Arc::new(peer(&options, "b", 60).await);
    let (_, cuts, now) = populate(&witness, 20, T0).await;
    let entry = alice(cuts[1], now);
    accept(&witness, &account(&entry), now).await;
    let from = entry.valid_from;

    let (current, node) = watch::channel(None);
    let (_task, file) = start(Arc::clone(&list), node, &private_file("behind")).await;
    let mut stream = connect(&file).await;
    stream.write_all(&file[2..34]).await.unwrap();
    stream.read_exact(&mut [0u8; 32]).await.unwrap();
    assert_eq!(ask(&mut stream, ALICE, from).await, 255);

    let time = Arc::new(AtomicI64::new(from));
    let run = async |list: &Arc<Registry>, me, listen, known| {
        let time = Arc::clone(&time);
        let clock: Clock = Arc::new(move || time.load(Ordering::Relaxed));
        let config = NodeConfig {
            door: door(),
            key: key(me),
            listen: vec![listen],
            max_incoming: 8,
            known,
            tick: Duration::from_millis(300),
        };
        Node::start(Arc::clone(list), config, clock).await.unwrap()
    };
    let addr = free_addr();
    let other = run(&witness, WITNESS, addr, vec![]).await;
    let key = pk(WITNESS);
    let mine = run(&list, 60, free_addr(), vec![KnownNode { key, addr }]).await;
    current.send_replace(Some(Arc::new(mine)));
    let mut level = 255;
    for _ in 0..400 {
        level = ask(&mut stream, ALICE, from).await;
        if level != 255 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(level, 2);

    // Sin poder comparar su lista, al pasar un día deja de contestar.
    drop(other);
    time.fetch_add(25 * 3_600, Ordering::Relaxed);
    assert_eq!(ask(&mut stream, ALICE, from).await, 255);
}
