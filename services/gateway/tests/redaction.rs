//! La capa de registros redacta por tipo: un secreto o una IP no llegan a la salida
//! (F1-T01, `docs/10` §5).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use common::{Capture, body_json, get, http};
use social_gateway::redact::{ClientIp, REDACTED_IP, REDACTED_SECRET, Secret};
use social_gateway::{Config, LogFormat, serve, telemetry};

const SECRET: &str = "s3cr3t-token-do-not-log";
// Una IP que no aparece en ningún otro sitio de la salida.
const IP: IpAddr = IpAddr::V4(Ipv4Addr::new(203, 0, 113, 77));

fn config(format: LogFormat) -> Config {
    let mut c = Config::from_lookup(|_| None).expect("defaults");
    c.log_format = format;
    c.log_filter = "trace".into();
    c
}

#[test]
fn redacting_types_never_show_their_value() {
    let secret = Secret::new(SECRET.to_owned());
    let ip = ClientIp::from(SocketAddr::new(IP, 4242));
    for shown in [
        format!("{secret:?}"),
        format!("{secret}"),
        format!("{secret:#?}"),
    ] {
        assert_eq!(shown, REDACTED_SECRET);
    }
    for shown in [format!("{ip:?}"), format!("{ip}")] {
        assert_eq!(shown, REDACTED_IP);
    }
    assert_eq!(secret.expose(), SECRET);
    assert_eq!(ip.expose(), IP);
}

async fn run_and_capture(format: LogFormat) -> (String, String) {
    let capture = Capture::default();
    let _guard =
        tracing::subscriber::set_default(telemetry::subscriber(&config(format), capture.clone()));

    // Valores sensibles registrados con todas las formas de campo de `tracing`.
    let secret = Secret::new(SECRET.to_owned());
    let ip = ClientIp::from(IP);
    tracing::info!(secret = ?secret, ip = ?ip, "debug fields");
    tracing::info!(secret = %secret, ip = %ip, "display fields");
    tracing::info!("in message {secret} {ip:?}");

    // Una petición real por TCP: el servidor ve la IP del par y la consulta.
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
        Duration::from_secs(1),
    ));
    let response = http(addr, &get("/v1/info?account=acct-in-query")).await;
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    assert_eq!(body_json(&response)["protocol_versions"][0], 1);
    let missing = http(addr, &get("/v1/accounts/acct-in-path")).await;
    assert!(missing.starts_with("HTTP/1.1 404"), "{missing}");
    // Un método inventado es texto libre del cliente.
    let odd = http(
        addr,
        "ACCT-IN-METHOD-0123456789 /v1/info HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    )
    .await;
    assert!(odd.starts_with("HTTP/1.1 405"), "{odd}");
    let _ = tx.send(());
    server.await.expect("join").expect("serve");
    (capture.text(), addr.ip().to_string())
}

fn assert_clean(out: &str, peer_ip: &str) {
    assert!(
        out.contains("OTHER"),
        "the unknown method was not grouped:\n{out}"
    );
    assert!(
        out.contains("request"),
        "the request was not traced:\n{out}"
    );
    assert!(
        out.contains("/v1/info"),
        "the route template is missing:\n{out}"
    );
    assert!(
        out.contains(REDACTED_SECRET) && out.contains(REDACTED_IP),
        "{out}"
    );
    for leaked in [
        SECRET,
        &IP.to_string(),
        peer_ip,
        "acct-in-query",
        "acct-in-path",
        "ACCT-IN-METHOD",
    ] {
        assert!(!out.contains(leaked), "«{leaked}» reached the logs:\n{out}");
    }
}

#[tokio::test]
async fn text_logs_carry_no_secret_ip_or_request_path() {
    let (out, peer_ip) = run_and_capture(LogFormat::Text).await;
    assert_clean(&out, &peer_ip);
}

#[tokio::test]
async fn json_logs_carry_no_secret_ip_or_request_path() {
    let (out, peer_ip) = run_and_capture(LogFormat::Json).await;
    assert_clean(&out, &peer_ip);
    for line in out.lines() {
        serde_json::from_str::<serde_json::Value>(line).expect("every line is JSON");
    }
}
