//! La dirección del par solo llega a los manejadores como `ClientIp` (I-4, F1-T01).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::net::SocketAddr;
use std::time::Duration;

use axum::extract::{ConnectInfo, Request};
use axum::routing::get;
use common::{get as get_req, http};
use social_gateway::redact::ClientIp;
use social_gateway::{app, serve_router};

async fn probe(req: Request) -> String {
    let ext = req.extensions();
    let has_client_ip = ext.get::<ConnectInfo<ClientIp>>().is_some();
    let has_socket_addr = ext.get::<ConnectInfo<SocketAddr>>().is_some();
    let ip_is_peer = ext
        .get::<ConnectInfo<ClientIp>>()
        .is_some_and(|ConnectInfo(ip)| ip.expose().is_loopback());
    format!("client_ip={has_client_ip} socket_addr={has_socket_addr} peer={ip_is_peer}")
}

#[tokio::test]
async fn handlers_see_client_ip_and_never_the_socket_address() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("addr");
    let router = app(common::offline_state()).route("/probe", get(probe));
    let (tx, rx) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(serve_router(
        listener,
        router,
        async {
            let _ = rx.await;
        },
        Duration::from_secs(1),
    ));
    let response = http(addr, &get_req("/probe")).await;
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    assert!(
        response.ends_with("client_ip=true socket_addr=false peer=true"),
        "{response}"
    );
    let _ = tx.send(());
    server.await.expect("join").expect("serve");
}
