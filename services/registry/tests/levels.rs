//! El nivel que se le da a la pasarela.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::sync::Arc;

use common::*;
use social_core::list::{ACCOUNT_VALIDITY, LEVEL_VALIDITY};
use social_registry::serve_levels;
use sqlx::PgPool;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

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
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(serve_levels(list, listener));

    let mut stream = TcpStream::connect(addr).await.unwrap();
    let from = entry.valid_from;
    assert_eq!(ask(&mut stream, ALICE, from - 1).await, 0);
    assert_eq!(ask(&mut stream, ALICE, from).await, 2);
    assert_eq!(ask(&mut stream, ALICE, from + LEVEL_VALIDITY).await, 1);
    assert_eq!(ask(&mut stream, ALICE, from + ACCOUNT_VALIDITY).await, 0);
    assert_eq!(ask(&mut stream, BOB, from).await, 0);
    // «No sé» no es «no tiene».
    pool.close().await;
    assert_eq!(ask(&mut stream, ALICE, from).await, 255);
}

#[sqlx::test]
async fn the_levels_are_only_served_to_this_machine(pool: PgPool) {
    let listener = TcpListener::bind("0.0.0.0:0").await.unwrap();
    let list = Arc::new(node(&pool, WITNESS));
    let error = serve_levels(list, listener).await.unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
}
