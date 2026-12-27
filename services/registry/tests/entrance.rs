//! Lo que ve la app: inscribirse y crear una cuenta por HTTP, con un nodo completo y
//! pruebas anónimas de verdad.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

use common::*;
use social_core::Json;
use social_core::list::next_mark;
use social_crypto::{MembershipIdentity, SecretKey32};
use social_registry::node::{MAX_NEW_ENTRY, Node, NodeConfig};
use social_registry::{Membership, serve_entrance};
use sqlx::PgPool;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;

/// Una petición HTTP/1.1. Devuelve el estado y el cuerpo.
async fn http(addr: SocketAddr, method: &str, path: &str, body: &[u8]) -> (u16, Vec<u8>) {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: nodo\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).await.unwrap();
    // El servidor puede contestar y cerrar sin leer todo un cuerpo demasiado grande.
    let _ = stream.write_all(body).await;
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer).await;
    let end = answer.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let status = std::str::from_utf8(&answer[9..12]).unwrap();
    (status.parse().unwrap(), answer[end + 4..].to_vec())
}

fn code(answer: &(u16, Vec<u8>)) -> (u16, String) {
    let json = Json::parse(&answer.1).unwrap();
    let error = json.as_object().unwrap()["error"].as_object().unwrap();
    (answer.0, error["code"].as_str().unwrap().to_owned())
}

const ENTRIES: &str = "/v1/list/entries";
const CUT: &str = "/v1/list/cuts/level2";

#[sqlx::test]
async fn a_person_joins_and_gets_an_account(pool: PgPool) {
    let list = Arc::new(node_with(&pool, &[WITNESS], Arc::new(Membership), WITNESS));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (current, node) = watch::channel(None);
    tokio::spawn(serve_entrance(listener, Arc::clone(&list), node));

    let person = |n: u8| MembershipIdentity::new(SecretKey32::from_bytes([n + 1; 32]));
    let join = |n: u8| invite_commitment(100 + u32::from(n), &person(n).commitment(), T0);
    // Con el portero cerrado, vale repetir más tarde.
    let answer = http(addr, "POST", ENTRIES, &join(0)).await;
    assert_eq!(code(&answer), (503, "E_NODE_BEHIND".to_owned()));

    let time = Arc::new(AtomicI64::new(T0));
    let clock = Arc::clone(&time);
    let config = NodeConfig {
        door: door(),
        key: key(WITNESS),
        listen: vec![],
        max_incoming: 0,
        known: vec![],
        tick: Duration::from_millis(200),
    };
    let clock = Arc::new(move || clock.load(Ordering::Relaxed));
    let node = Node::start(Arc::clone(&list), config, clock).await.unwrap();
    current.send_replace(Some(Arc::new(node)));

    let first = http(addr, "POST", ENTRIES, &join(0)).await;
    assert_eq!(first.0, 200);
    assert_eq!(id_of(&first.1), id_of(&join(0)));
    // Repetir devuelve lo mismo.
    assert_eq!(http(addr, "POST", ENTRIES, &join(0)).await, first);
    for n in 1..20 {
        assert_eq!(http(addr, "POST", ENTRIES, &join(n)).await.0, 200);
    }
    let answer = http(addr, "GET", CUT, b"").await;
    assert_eq!(code(&answer), (404, "E_NOT_FOUND".to_owned()));

    // A la hora fija, el nodo publica el corte y la app hace la prueba con él.
    let now = next_mark(T0) + 60;
    time.store(now, Ordering::Relaxed);
    let limit = Instant::now() + Duration::from_secs(40);
    let cut = loop {
        let (status, raw) = http(addr, "GET", CUT, b"").await;
        if status == 200 {
            break raw;
        }
        assert!(Instant::now() < limit, "no hay corte");
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    let parsed = Json::parse(&cut).unwrap();
    let body = parsed.as_object().unwrap()["body"].as_object().unwrap();
    let members: Vec<[u8; 32]> = body["commitments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            hex::decode(c.as_str().unwrap())
                .unwrap()
                .try_into()
                .unwrap()
        })
        .collect();
    let account = |who: u32| {
        let a = Acct {
            account: who,
            ..alice(id_of(&cut), now)
        };
        let scope = format!("social/v1/acct/0/epoch/{}", a.epoch);
        let me = person(7);
        account_with(&a, &me.code(scope.as_bytes()), |id| {
            Some(me.prove(&members, scope.as_bytes(), id).unwrap().proof)
        })
    };
    let made = http(addr, "POST", ENTRIES, &account(ALICE)).await;
    assert_eq!(made.0, 200);
    let starts = next_mark(now);
    assert_eq!(list.level(&pk(ALICE), starts).await.unwrap(), Some(2));
    let answer = http(addr, "POST", ENTRIES, &account(BOB)).await;
    assert_eq!(code(&answer), (400, "E_CODE_USED".to_owned()));
}

#[sqlx::test]
async fn what_is_not_an_entry_is_refused(pool: PgPool) {
    let list = Arc::new(node(&pool, WITNESS));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (_current, node) = watch::channel(None);
    tokio::spawn(serve_entrance(listener, Arc::clone(&list), node));

    let huge = vec![b'0'; MAX_NEW_ENTRY + 1];
    for (method, path, body, expected) in [
        ("POST", ENTRIES, &huge[..], (413, "E_ENTRY_TOO_LARGE")),
        ("GET", ENTRIES, b"", (405, "E_METHOD_NOT_ALLOWED")),
        ("GET", "/v1/list/cuts/level9", b"", (404, "E_NOT_FOUND")),
        ("GET", "/", b"", (404, "E_NOT_FOUND")),
    ] {
        let answer = http(addr, method, path, body).await;
        assert_eq!(code(&answer), (expected.0, expected.1.to_owned()));
    }

    // No se abre a la red.
    let open = TcpListener::bind("0.0.0.0:0").await.unwrap();
    let (_other, node) = watch::channel(None);
    assert!(serve_entrance(open, list, node).await.is_err());
}
