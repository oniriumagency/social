//! Cierre ordenado (F1-T01).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::time::{Duration, Instant};

use common::{get, http};
use social_gateway::serve;
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;

#[tokio::test]
async fn stops_when_signalled() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("addr");
    let (tx, rx) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(serve(
        listener,
        common::offline_state(),
        async {
            let _ = rx.await;
        },
        Duration::from_secs(5),
    ));
    assert!(
        http(addr, &get("/v1/info"))
            .await
            .starts_with("HTTP/1.1 200")
    );
    let _ = tx.send(());
    tokio::time::timeout(Duration::from_secs(5), server)
        .await
        .expect("stopped in time")
        .expect("join")
        .expect("serve");
    assert!(
        TcpStream::connect(addr).await.is_err(),
        "still accepting connections"
    );
}

#[tokio::test]
async fn an_unfinished_request_does_not_block_shutdown_past_the_grace_period() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("addr");
    let (tx, rx) = tokio::sync::oneshot::channel::<()>();
    let grace = Duration::from_millis(300);
    let server = tokio::spawn(serve(
        listener,
        common::offline_state(),
        async {
            let _ = rx.await;
        },
        grace,
    ));
    // Una petición que nunca termina de llegar mantiene la conexión abierta.
    let mut slow = TcpStream::connect(addr).await.expect("connect");
    slow.write_all(b"GET /v1/info HTTP/1.1\r\nHost: localhost\r\n")
        .await
        .expect("write");
    tokio::time::sleep(Duration::from_millis(50)).await;
    let started = Instant::now();
    let _ = tx.send(());
    tokio::time::timeout(Duration::from_secs(5), server)
        .await
        .expect("stopped in time")
        .expect("join")
        .expect("serve");
    assert!(started.elapsed() >= grace, "closed before the grace period");
}
