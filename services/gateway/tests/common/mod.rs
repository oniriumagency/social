//! Utilidades compartidas por las pruebas de la pasarela.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![allow(dead_code)]

pub mod world;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use social_core::vectors::{MemoryContext, T0, ZONE};
use social_core::{Json, ValidationContext};
use social_gateway::{AppState, app};
use sqlx::PgPool;
use tower::ServiceExt;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tracing_subscriber::fmt::MakeWriter;

/// Búfer en memoria que captura la salida de las trazas.
#[derive(Clone, Default)]
pub struct Capture(Arc<Mutex<Vec<u8>>>);

impl Capture {
    pub fn text(&self) -> String {
        let buf = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        String::from_utf8_lossy(&buf).into_owned()
    }
}

pub struct CaptureWriter(Arc<Mutex<Vec<u8>>>);

impl Write for CaptureWriter {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        let mut buf = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        buf.extend_from_slice(data);
        Ok(data.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Capture {
    type Writer = CaptureWriter;
    fn make_writer(&'a self) -> Self::Writer {
        CaptureWriter(Arc::clone(&self.0))
    }
}

/// Envía una petición HTTP/1.1 cruda y devuelve la respuesta completa.
pub async fn http(addr: std::net::SocketAddr, request: &str) -> String {
    let mut stream = TcpStream::connect(addr).await.expect("connect");
    stream.write_all(request.as_bytes()).await.expect("write");
    let mut out = Vec::new();
    stream.read_to_end(&mut out).await.expect("read");
    String::from_utf8_lossy(&out).into_owned()
}

/// Petición GET con cierre de conexión.
pub fn get(path: &str) -> String {
    format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
}

/// Cuerpo JSON de una respuesta HTTP cruda.
pub fn body_json(response: &str) -> serde_json::Value {
    let body = response.split("\r\n\r\n").nth(1).expect("body");
    serde_json::from_str(body).expect("json body")
}

/// Estado de la API con un grupo de conexiones perezoso que nunca conecta: para las
/// pruebas de rutas que no tocan la base de datos.
pub fn offline_state() -> social_gateway::AppState {
    let pool = sqlx::postgres::PgPoolOptions::new()
        .connect_lazy("postgres://offline@127.0.0.1:1/offline")
        .expect("lazy pool");
    social_gateway::AppState::new(pool, social_gateway::Keys::default())
}

pub fn suite(name: &str) -> Json {
    let path = format!("{}/../../spec/vectors/{name}", env!("CARGO_MANIFEST_DIR"));
    Json::parse(&std::fs::read(path).expect("vector file")).expect("vector json")
}

/// Una lista pública que da los niveles del contexto.
pub async fn levels_of(ctx: MemoryContext) -> PathBuf {
    list_service(THEIRS, move |account, at| {
        ctx.attestation(account, at).map_or(0, |a| a.level)
    })
    .await
}

pub async fn post(state: &AppState, body: impl Into<Body>) -> (StatusCode, serde_json::Value) {
    let req = Request::builder()
        .method("POST")
        .uri("/v1/events")
        .header("content-type", "application/json")
        .body(body.into())
        .unwrap();
    let res = app(state.clone()).oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).expect("json body"))
}

/// Llave de prueba `n` del contexto de `validation.json` (semilla sintética y pública).
pub fn test_key(n: u8) -> social_crypto::SigningKey {
    let mut seed = [0u8; 32];
    seed[0] = n;
    seed[31] = 0xa7;
    social_crypto::SigningKey::from_seed(&social_crypto::SecretKey32::from_bytes(seed))
}

pub fn key_for(pk: [u8; 32]) -> social_crypto::SigningKey {
    (1..=social_core::vectors::TEST_KEYS)
        .map(test_key)
        .find(|k| k.verifying_key().to_bytes() == pk)
        .expect("a test key")
}

pub fn device_post(account: [u8; 32], device: &social_crypto::SigningKey, at: i64) -> Vec<u8> {
    zone_post(account, device, at, (ZONE, "home"), None)
}

/// Una publicación firmada por un dispositivo, o una respuesta a `root`.
pub fn zone_post(
    account: [u8; 32],
    device: &social_crypto::SigningKey,
    at: i64,
    (zone, mode): (&str, &str),
    root: Option<&str>,
) -> Vec<u8> {
    let zone = [("id", zone), ("mode", mode)].map(|(k, v)| (k.to_owned(), Json::from(v)));
    let mut content = std::collections::BTreeMap::from([
        ("text".to_owned(), Json::from("hola")),
        ("lang".to_owned(), Json::from("es")),
        ("zone".to_owned(), Json::Object(zone.into())),
    ]);
    if let Some(root) = root {
        content.insert("root".to_owned(), Json::from(root));
        content.insert("reply_to".to_owned(), Json::from(root));
    }
    social_core::UnsignedEvent {
        account,
        signer: device.verifying_key().to_bytes(),
        created_at: at,
        kind: "post.create".to_owned(),
        tags: Vec::new(),
        content,
    }
    .sign(device)
    .expect("sign")
    .to_canonical_vec()
}

/// Catálogo inventado: de la global a dos barrios de la localidad [`ZONE`], y otra localidad.
pub const CATALOG: [(&str, i16, Option<&str>); 8] = [
    ("z_global", 0, None),
    ("z_continent", 1, Some("z_global")),
    ("z_country", 2, Some("z_continent")),
    ("z_city", 3, Some("z_country")),
    (ZONE, 4, Some("z_city")),
    ("z_00000000000a", 4, Some("z_city")),
    ("z_00000000000b", 5, Some(ZONE)),
    ("z_00000000000c", 5, Some(ZONE)),
];

/// Carga el catálogo inventado y las particiones de las fechas de los vectores.
pub async fn load_zones(pool: &PgPool) {
    for (id, level, parent) in CATALOG {
        sqlx::query(
            "INSERT INTO zones (id, level, parent_id, names, catalog_version)
             VALUES ($1, $2, $3, jsonb_build_object('es', $1), 1)",
        )
        .bind(id)
        .bind(level)
        .bind(parent)
        .execute(pool)
        .await
        .unwrap();
    }
    social_gateway::partitions::ensure(pool, T0).await.unwrap();
}

pub const OURS: [u8; 32] = [7; 32];
pub const THEIRS: [u8; 32] = [8; 32];

/// Hace de servicio de la lista: comprueba la clave y contesta a cada pregunta lo que diga
/// `answer`. Como comprobante da un texto con la pregunta. Devuelve el archivo que dejaría escrito.
pub async fn list_service(
    proof: [u8; 32],
    answer: impl Fn(&[u8; 32], i64) -> u8 + Send + 'static,
) -> PathBuf {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut key = [0u8; 32];
            stream.read_exact(&mut key).await.unwrap();
            assert_eq!(key, OURS);
            stream.write_all(&proof).await.unwrap();
            let mut question = [0u8; 41];
            while stream.read_exact(&mut question).await.is_ok() {
                let account = question[..32].try_into().unwrap();
                let at = i64::from_be_bytes(question[32..40].try_into().unwrap());
                let level = answer(&account, at);
                let mut said = vec![level];
                if question[40] == 1 {
                    let entry = list_entry(&account, at);
                    let count = u32::from((1..=3).contains(&level));
                    said.extend(count.to_be_bytes());
                    if count == 1 {
                        said.extend(u32::try_from(entry.len()).unwrap().to_be_bytes());
                        said.extend(entry.as_bytes());
                    }
                }
                // Quien pregunta puede haberse ido ya.
                let _ = stream.write_all(&said).await;
            }
        }
    });
    list_file(port)
}

/// La página sin sus comprobantes, que tienen sus propias pruebas en `proofs.rs`.
pub fn without_proofs(mut page: serde_json::Value) -> serde_json::Value {
    let proofs = page.as_object_mut().unwrap().remove("proofs");
    assert!(proofs.is_some_and(|p| p["grants"].is_array() && p["entries"].is_array()));
    page
}

/// Lo que [`list_service`] da como comprobante.
pub fn list_entry(account: &[u8; 32], at: i64) -> String {
    format!("{}@{at}", hex::encode(account))
}

pub fn list_file(port: u16) -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("levels-{n}"));
    std::fs::write(&file, [&port.to_be_bytes()[..], &OURS, &THEIRS].concat()).unwrap();
    file
}
