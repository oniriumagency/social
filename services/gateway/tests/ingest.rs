//! Ingesta de eventos: `POST /v1/events` (F1-T03).
//!
//! Corren contra un PostgreSQL real con las migraciones aplicadas. Los vectores dorados
//! pasan por HTTP con su contexto (delegaciones, atestaciones y llaves) cargado en la base.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use social_core::vectors::{MemoryContext, load_context};
use social_core::{Json, MAX_EVENT_BYTES};
use social_gateway::store::Lookup;
use social_gateway::{AppState, Keys, app};
use sqlx::{PgPool, Row};
use tower::ServiceExt;

fn suite(name: &str) -> Json {
    let path = format!("{}/../../spec/vectors/{name}", env!("CARGO_MANIFEST_DIR"));
    Json::parse(&std::fs::read(path).expect("vector file")).expect("vector json")
}

fn list<'a>(suite: &'a Json, key: &str) -> &'a [Json] {
    suite.as_object().unwrap()[key].as_array().unwrap()
}

fn field<'a>(vector: &'a Json, key: &str) -> &'a str {
    vector.as_object().unwrap()[key].as_str().unwrap()
}

fn expected_error(vector: &Json) -> &str {
    vector.as_object().unwrap()["expect"].as_object().unwrap()["error"]
        .as_str()
        .unwrap()
}

/// Carga en la base las delegaciones y atestaciones del contexto de los vectores.
async fn load_into_db(pool: &PgPool, ctx: &MemoryContext) {
    for ((account, device), history) in &ctx.grants {
        for g in history {
            sqlx::query(
                "INSERT INTO device_grants (account, device, caps, granted_at, expires_at, revoked_at)
                 VALUES ($1, $2, $3, $4, $5, $6)",
            )
            .bind(&account[..])
            .bind(&device[..])
            .bind(&g.caps)
            .bind(g.granted_at)
            .bind(g.expires_at)
            .bind(g.revoked_at)
            .execute(pool)
            .await
            .unwrap();
        }
    }
    for (account, list) in &ctx.attestations {
        for a in list {
            sqlx::query(
                "INSERT INTO attestations (account, valid_from, expires_at, level) VALUES ($1, $2, $3, $4)",
            )
            .bind(&account[..])
            .bind(a.valid_from)
            .bind(a.expires_at)
            .bind(i16::from(a.level))
            .execute(pool)
            .await
            .unwrap();
        }
    }
}

/// Estado con el contexto de `validation.json` y un reloj fijo.
async fn vector_state(pool: &PgPool, now: i64) -> AppState {
    let ctx = load_context(&suite("validation.json")).expect("context");
    load_into_db(pool, &ctx).await;
    AppState::new(
        pool.clone(),
        Keys {
            registry: ctx.registry_keys.clone(),
            operator: ctx.operator_keys.clone(),
        },
    )
    .with_clock(move || now)
}

async fn post(state: &AppState, body: impl Into<Body>) -> (StatusCode, serde_json::Value) {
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

/// Reloj del servidor igual al `created_at` del evento: así el paso 7 no interfiere.
fn created_at(raw: &str) -> i64 {
    Lookup::from_bytes(raw.as_bytes()).map_or(0, |l| l.created_at)
}

async fn stored_raw(pool: &PgPool, id_hex: &str) -> Option<Vec<u8>> {
    sqlx::query("SELECT raw FROM events WHERE id = $1")
        .bind(hex::decode(id_hex).unwrap())
        .fetch_optional(pool)
        .await
        .unwrap()
        .map(|r| r.get("raw"))
}

#[sqlx::test]
async fn every_invalid_golden_vector_is_rejected_with_its_exact_code(pool: PgPool) {
    let state = vector_state(&pool, 0).await;
    let mut checked = 0;
    for file in ["envelope.json", "validation.json"] {
        let s = suite(file);
        for vector in list(&s, "invalid") {
            let raw = field(vector, "event");
            let state = state.clone().with_clock({
                let now = created_at(raw);
                move || now
            });
            let (status, body) = post(&state, raw.to_owned()).await;
            let expected = expected_error(vector);
            assert_eq!(
                body["error"]["code"],
                expected,
                "{file}: {}",
                field(vector, "name")
            );
            let want = if expected == "E_EVENT_TOO_LARGE" {
                StatusCode::PAYLOAD_TOO_LARGE
            } else {
                StatusCode::BAD_REQUEST
            };
            assert_eq!(status, want, "{file}: {}", field(vector, "name"));
            checked += 1;
        }
    }
    assert_eq!(checked, 28 + 41, "all invalid vectors were checked");
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM events")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0, "no invalid event is stored");
}

#[sqlx::test]
async fn every_valid_golden_vector_is_stored_once_with_its_exact_bytes(pool: PgPool) {
    let state = vector_state(&pool, 0).await;
    let s = suite("validation.json");
    let mut stored = 0;
    for vector in list(&s, "valid") {
        let raw = field(vector, "event");
        let name = field(vector, "name");
        let state = state.clone().with_clock({
            let now = created_at(raw);
            move || now
        });
        let kind = Json::parse(raw.as_bytes()).unwrap().as_object().unwrap()["kind"]
            .as_str()
            .unwrap()
            .to_owned();

        let (status, body) = post(&state, raw.to_owned()).await;
        if kind == "auth.request" {
            assert_eq!(status, StatusCode::BAD_REQUEST, "{name}");
            assert_eq!(body["error"]["code"], "E_KIND_NOT_ACCEPTED", "{name}");
            continue;
        }
        assert_eq!(status, StatusCode::CREATED, "{name}: {body}");
        let id = body["id"].as_str().unwrap().to_owned();
        assert_eq!(
            stored_raw(&pool, &id).await.as_deref(),
            Some(raw.as_bytes()),
            "{name}"
        );

        let (again, body2) = post(&state, raw.to_owned()).await;
        assert_eq!(again, StatusCode::OK, "{name}: duplicate");
        assert_eq!(body2["id"], body["id"]);
        stored += 1;
    }
    assert_eq!(stored, 25);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM events")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 25, "each event is stored once");
}

/// La pasarela valida contra la base: sin delegación ni atestación, el mismo evento falla.
#[sqlx::test]
async fn validation_reads_delegations_and_attestations_from_the_database(pool: PgPool) {
    let ctx = load_context(&suite("validation.json")).unwrap();
    let state = AppState::new(
        pool.clone(),
        Keys {
            registry: ctx.registry_keys.clone(),
            operator: ctx.operator_keys.clone(),
        },
    );
    let s = suite("validation.json");
    let raw = field(&list(&s, "valid")[0], "event").to_owned();
    let now = created_at(&raw);
    let state = state.with_clock(move || now);

    let (status, body) = post(&state, raw.clone()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "E_DELEGATION_MISSING");

    // Con las delegaciones pero sin atestaciones.
    let grants_only = MemoryContext {
        grants: ctx.grants.clone(),
        ..MemoryContext::default()
    };
    load_into_db(&pool, &grants_only).await;
    let (_, body) = post(&state, raw.clone()).await;
    assert_eq!(body["error"]["code"], "E_ATTESTATION_MISSING");

    let attestations_only = MemoryContext {
        attestations: ctx.attestations.clone(),
        ..MemoryContext::default()
    };
    load_into_db(&pool, &attestations_only).await;
    let (status, _) = post(&state, raw).await;
    assert_eq!(status, StatusCode::CREATED);
}

#[sqlx::test]
async fn step_7_rejects_events_more_than_ten_minutes_off(pool: PgPool) {
    let s = suite("validation.json");
    let raw = field(&list(&s, "valid")[0], "event").to_owned();
    let t = created_at(&raw);
    let state = vector_state(&pool, t).await;

    for (now, ok) in [
        (t + 600, true),
        (t - 600, true),
        (t + 601, false),
        (t - 601, false),
    ] {
        let (status, body) = post(&state.clone().with_clock(move || now), raw.clone()).await;
        if ok {
            assert!(status.is_success(), "now = t{:+}: {body}", now - t);
        } else {
            assert_eq!(status, StatusCode::BAD_REQUEST, "now = t{:+}", now - t);
            assert_eq!(body["error"]["code"], "E_CLOCK_SKEW");
        }
    }
}

/// El reloj se comprueba después de la validación universal: un evento inválido y
/// desfasado da el código de su primer fallo, como en cualquier receptor.
#[sqlx::test]
async fn universal_validation_runs_before_the_clock(pool: PgPool) {
    let state = vector_state(&pool, 0).await;
    let s = suite("validation.json");
    let vector = &list(&s, "invalid")[0];
    let (_, body) = post(&state, field(vector, "event").to_owned()).await;
    assert_eq!(body["error"]["code"], expected_error(vector));
}

#[sqlx::test]
async fn oversized_bodies_are_rejected_before_parsing(pool: PgPool) {
    let state = vector_state(&pool, 0).await;
    let (status, body) = post(&state, vec![b' '; MAX_EVENT_BYTES + 1]).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(body["error"]["code"], "E_EVENT_TOO_LARGE");

    let (status, body) = post(&state, vec![b'{'; 1024 * 1024]).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(body["error"]["code"], "E_EVENT_TOO_LARGE");
}

#[sqlx::test]
async fn garbage_is_rejected_with_core_codes(pool: PgPool) {
    let state = vector_state(&pool, 0).await;
    for (body, code) in [
        ("", "E_JSON_INVALID"),
        ("not json", "E_JSON_INVALID"),
        ("{\"a\":null}", "E_JSON_NULL"),
        ("{\"a\":1.5}", "E_JSON_FLOAT"),
        ("{}", "E_SCHEMA"),
    ] {
        let (status, json) = post(&state, body.to_owned()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body:?}");
        assert_eq!(json["error"]["code"], code, "{body:?}");
    }
}

/// Envíos simultáneos del mismo evento: se guarda una vez y todos reciben éxito.
#[sqlx::test]
async fn concurrent_duplicates_are_stored_once(pool: PgPool) {
    let s = suite("validation.json");
    let raw = field(&list(&s, "valid")[0], "event").to_owned();
    let t = created_at(&raw);
    let state = vector_state(&pool, t).await;
    let mut tasks = Vec::new();
    for _ in 0..8 {
        let (state, raw) = (state.clone(), raw.clone());
        tasks.push(tokio::spawn(async move { post(&state, raw).await.0 }));
    }
    let mut created = 0;
    for t in tasks {
        match t.await.unwrap() {
            StatusCode::CREATED => created += 1,
            StatusCode::OK => {}
            other => panic!("unexpected status {other}"),
        }
    }
    assert_eq!(created, 1);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM events")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
}

/// Un fallo de la base no filtra detalles: 500 con E_INTERNAL.
#[sqlx::test]
async fn storage_failures_are_internal_errors_without_detail(pool: PgPool) {
    let state = vector_state(&pool, 0).await;
    let s = suite("validation.json");
    let raw = field(&list(&s, "valid")[0], "event").to_owned();
    let now = created_at(&raw);
    sqlx::query("ALTER TABLE events RENAME TO events_gone")
        .execute(&pool)
        .await
        .unwrap();
    let (status, body) = post(&state.with_clock(move || now), raw).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(body["error"]["code"], "E_INTERNAL");
    assert_eq!(body["error"]["message"], "internal error");
}

/// Los eventos que fallan antes del paso 5 (forma, identificador, firma) se rechazan sin
/// leer delegaciones ni atestaciones: siguen dando su código aunque esas tablas fallen.
#[sqlx::test]
async fn events_failing_before_step_5_do_not_read_state(pool: PgPool) {
    let state = vector_state(&pool, 0).await;
    for table in ["device_grants", "attestations"] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "ALTER TABLE {table} RENAME TO {table}_gone"
        )))
        .execute(&pool)
        .await
        .unwrap();
    }
    let s = suite("envelope.json");
    let mut checked = 0;
    for vector in list(&s, "invalid") {
        let code = expected_error(vector);
        let Some(event) = vector.as_object().unwrap().get("event") else {
            continue;
        };
        let Some(raw) = event.as_str() else { continue };
        let (_, body) = post(&state, raw.to_owned()).await;
        assert_eq!(body["error"]["code"], code, "{}", field(vector, "name"));
        checked += 1;
    }
    assert!(checked > 0);
    // Uno válido de dispositivo sí necesita su estado: sin las tablas es un error interno.
    let v = suite("validation.json");
    let raw = field(&list(&v, "valid")[0], "event").to_owned();
    let now = created_at(&raw);
    let (status, _) = post(&state.with_clock(move || now), raw).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
}

#[test]
fn lookup_reads_account_signer_and_time_or_nothing() {
    let s = suite("validation.json");
    let raw = field(&list(&s, "valid")[0], "event");
    let l = Lookup::from_bytes(raw.as_bytes()).expect("lookup");
    assert_eq!(l.created_at, created_at(raw));
    assert_ne!(l.account, l.signer, "first vector is signed by a device");
    for bad in [
        &b""[..],
        b"[]",
        b"{\"account\":\"zz\"}",
        b"{\"account\":1,\"signer\":2,\"created_at\":3}",
    ] {
        assert!(Lookup::from_bytes(bad).is_none());
    }
}

#[sqlx::test]
async fn info_publishes_the_configured_registry_keys(pool: PgPool) {
    let state = AppState::new(
        pool,
        Keys {
            registry: vec![[0xab; 32]],
            operator: vec![[0xcd; 32]],
        },
    );
    let req = Request::builder()
        .uri("/v1/info")
        .body(Body::empty())
        .unwrap();
    let res = app(state).oneshot(req).await.unwrap();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        body["registry_keys"],
        serde_json::json!([hex::encode([0xab; 32])])
    );
    assert!(!String::from_utf8_lossy(&bytes).contains(&hex::encode([0xcd; 32])));
}

/// Llave de prueba `n` del contexto de `validation.json` (semilla sintética y pública).
fn test_key(n: u8) -> social_crypto::SigningKey {
    let mut seed = [0u8; 32];
    seed[0] = n;
    seed[31] = 0xa7;
    social_crypto::SigningKey::from_seed(&social_crypto::SecretKey32::from_bytes(seed))
}

/// El protocolo admite el carácter nulo en un texto (`jsonb` lo rechazaría). La pasarela
/// lo acepta y devuelve los mismos bytes, sin reordenar nada.
#[sqlx::test]
async fn a_valid_event_with_a_nul_character_is_stored_byte_for_byte(pool: PgPool) {
    let ctx = load_context(&suite("validation.json")).unwrap();
    // Una cuenta con atestación vigente y su llave raíz.
    let (account, attestation) = ctx
        .attestations
        .iter()
        .map(|(a, l)| (*a, l[0]))
        .next()
        .unwrap();
    let key = (1..=social_core::vectors::TEST_KEYS)
        .map(test_key)
        .find(|k| k.verifying_key().to_bytes() == account)
        .expect("the attested account is a test key");
    let now = attestation.valid_from + 60;
    let mut content = std::collections::BTreeMap::new();
    content.insert("name".to_owned(), Json::from("a\u{0}b"));
    let event = social_core::UnsignedEvent {
        account,
        signer: account,
        created_at: now,
        kind: "account.profile".to_owned(),
        tags: Vec::new(),
        content,
    }
    .sign(&key)
    .expect("sign");
    let raw = event.to_canonical_vec();
    assert!(
        raw.windows(6).any(|w| w == b"\\u0000"),
        "the canonical form escapes NUL"
    );

    let state = vector_state(&pool, now).await;
    let (status, body) = post(&state, raw.clone()).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(
        stored_raw(&pool, body["id"].as_str().unwrap()).await,
        Some(raw)
    );
}

fn key_for(pk: [u8; 32]) -> social_crypto::SigningKey {
    (1..=social_core::vectors::TEST_KEYS)
        .map(test_key)
        .find(|k| k.verifying_key().to_bytes() == pk)
        .expect("a test key")
}

fn device_post(account: [u8; 32], device: &social_crypto::SigningKey, at: i64) -> Vec<u8> {
    let mut zone = std::collections::BTreeMap::new();
    zone.insert("id".to_owned(), Json::from(social_core::vectors::ZONE));
    zone.insert("mode".to_owned(), Json::from("home"));
    let mut content = std::collections::BTreeMap::new();
    content.insert("text".to_owned(), Json::from("hola"));
    content.insert("lang".to_owned(), Json::from("es"));
    content.insert("zone".to_owned(), Json::Object(zone));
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

/// Con varias delegaciones del mismo dispositivo, cuenta la vigente en `created_at`:
/// renovar no invalida lo firmado antes, y una revocación afecta solo a su delegación.
#[sqlx::test]
async fn the_delegation_that_counts_is_the_one_in_force_at_created_at(pool: PgPool) {
    let ctx = load_context(&suite("validation.json")).unwrap();
    let attested = MemoryContext {
        attestations: ctx.attestations.clone(),
        ..MemoryContext::default()
    };
    load_into_db(&pool, &attested).await;
    let (&(account, device_pk), _) = ctx.grants.iter().next().unwrap();
    let device = key_for(device_pk);
    let caps = vec!["post.create".to_owned()];
    let day = 86_400;
    let (g1, revoked, g2) = (1_789_200_000_i64, 1_789_500_000_i64, 1_789_600_000_i64);
    for (granted_at, revoked_at) in [(g1, Some(revoked)), (g2, None)] {
        sqlx::query(
            "INSERT INTO device_grants (account, device, caps, granted_at, expires_at, revoked_at)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(&account[..])
        .bind(&device_pk[..])
        .bind(&caps)
        .bind(granted_at)
        .bind(granted_at + 80 * day)
        .bind(revoked_at)
        .execute(&pool)
        .await
        .unwrap();
    }
    let state = AppState::new(pool.clone(), Keys::default());
    for (at, expect) in [
        (g1 + 1_000, "created"),
        (revoked + 1_000, "E_DELEGATION_REVOKED"),
        (g2 + 1_000, "created"),
    ] {
        let raw = device_post(account, &device, at);
        let (status, body) = post(&state.clone().with_clock(move || at), raw).await;
        if expect == "created" {
            assert_eq!(status, StatusCode::CREATED, "at {at}: {body}");
        } else {
            assert_eq!(body["error"]["code"], expect, "at {at}");
        }
    }
    // Antes de cualquier delegación no hay ninguna vigente.
    let at = g1 - 1_000;
    let (status, body) = post(
        &state.with_clock(move || at),
        device_post(account, &device, at),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], "E_DELEGATION_EXPIRED", "{body}");
}

/// Cuerpo enviado por trozos que cuenta cuántos bytes lee el servidor y puede cortarse
/// con un error de red tras los primeros trozos.
fn counted_stream(
    chunk: &'static [u8],
    chunks: usize,
    fail_after: Option<usize>,
    pulled: std::sync::Arc<std::sync::atomic::AtomicUsize>,
) -> Body {
    let stream = futures_util::stream::unfold(0usize, move |i| {
        let pulled = pulled.clone();
        async move {
            if fail_after == Some(i) {
                return Some((Err(std::io::Error::other("connection reset")), i + 1));
            }
            if i >= chunks {
                return None;
            }
            pulled.fetch_add(chunk.len(), std::sync::atomic::Ordering::SeqCst);
            Some((Ok::<_, std::io::Error>(chunk), i + 1))
        }
    });
    Body::from_stream(stream)
}

/// El límite de lectura se aplica mientras llega el cuerpo: de un envío enorme el
/// servidor no lee mucho más que el máximo de un evento.
#[sqlx::test]
async fn the_read_limit_stops_reading_a_huge_body(pool: PgPool) {
    let state = vector_state(&pool, 0).await;
    let pulled = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    // 64 MiB en trozos de 1 KiB.
    let body = counted_stream(&[b' '; 1024], 64 * 1024, None, pulled.clone());
    let (status, json) = post(&state, body).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(json["error"]["code"], "E_EVENT_TOO_LARGE");
    let read = pulled.load(std::sync::atomic::Ordering::SeqCst);
    assert!(read <= MAX_EVENT_BYTES + 2 * 1024, "read {read} bytes");
}

/// Un cuerpo que se corta a medias no es «demasiado grande»: es JSON inválido.
#[sqlx::test]
async fn a_truncated_body_is_not_reported_as_too_large(pool: PgPool) {
    let state = vector_state(&pool, 0).await;
    let pulled = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let body = counted_stream(b"{\"id\"", 10, Some(1), pulled);
    let (status, json) = post(&state, body).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{json}");
    assert_eq!(json["error"]["code"], "E_JSON_INVALID");
}

/// Atestaciones solapadas: dos vigentes a la vez para la misma cuenta. Cuenta la de
/// `valid_from` mayor (D-25, ADR-027). Los vectores dorados cubren también el caso en que
/// la más reciente baja el nivel.
#[sqlx::test]
async fn overlapping_attestations_use_the_most_recent(pool: PgPool) {
    let account_key = test_key(1);
    let account = account_key.verifying_key().to_bytes();
    let t0 = social_core::vectors::T0;
    let day = 86_400;
    // Nivel 1 desde t0 y nivel 2 desde t0 + 10 días; ambas vigentes 100 días.
    for (valid_from, level) in [(t0, 1i16), (t0 + 10 * day, 2)] {
        sqlx::query(
            "INSERT INTO attestations (account, valid_from, expires_at, level) VALUES ($1, $2, $3, $4)",
        )
        .bind(&account[..])
        .bind(valid_from)
        .bind(valid_from + 100 * day)
        .bind(level)
        .execute(&pool)
        .await
        .unwrap();
    }
    let profile = |at: i64| {
        let mut content = std::collections::BTreeMap::new();
        content.insert("name".to_owned(), Json::from("Ana"));
        content.insert("avatar".to_owned(), Json::from(social_core::vectors::CID));
        social_core::UnsignedEvent {
            account,
            signer: account,
            created_at: at,
            kind: "account.profile".to_owned(),
            tags: Vec::new(),
            content,
        }
        .sign(&account_key)
        .expect("sign")
        .to_canonical_vec()
    };
    let state = AppState::new(pool.clone(), Keys::default());
    // Antes de la de nivel 2 solo vale la de nivel 1: la imagen no se acepta.
    let at = t0 + day;
    let (_, body) = post(&state.clone().with_clock(move || at), profile(at)).await;
    assert_eq!(body["error"]["code"], "E_LEVEL_INSUFFICIENT", "{body}");
    // Con las dos vigentes cuenta la más reciente (nivel 2).
    let at = t0 + 20 * day;
    let (status, body) = post(&state.with_clock(move || at), profile(at)).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
}

const OURS: [u8; 32] = [7; 32];
const THEIRS: [u8; 32] = [8; 32];

/// Hace de servicio de la lista: comprueba la pregunta y contesta siempre lo mismo.
/// Devuelve el archivo que dejaría escrito.
async fn list_service(
    name: &str,
    proof: [u8; 32],
    answer: u8,
    account: [u8; 32],
    at: i64,
) -> std::path::PathBuf {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut question = [0u8; 72];
            stream.read_exact(&mut question).await.unwrap();
            assert_eq!(question[..32], OURS);
            assert_eq!(question[32..64], account);
            assert_eq!(question[64..], at.to_be_bytes());
            stream
                .write_all(&[&proof[..], &[answer]].concat())
                .await
                .unwrap();
        }
    });
    list_file(name, port)
}

fn list_file(name: &str, port: u16) -> std::path::PathBuf {
    let file = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("levels-{name}"));
    std::fs::write(&file, [&port.to_be_bytes()[..], &OURS, &THEIRS].concat()).unwrap();
    file
}

/// El nivel sale de la lista pública; si no contesta, no se rechaza para siempre a nadie.
#[sqlx::test]
async fn the_level_comes_from_the_public_list(pool: PgPool) {
    let s = suite("validation.json");
    let vector = list(&s, "valid")
        .iter()
        .find(|v| field(v, "event").contains("\"kind\":\"post.create\""))
        .unwrap();
    let raw = field(vector, "event").to_owned();
    let l = Lookup::from_bytes(raw.as_bytes()).unwrap();
    let state = vector_state(&pool, l.created_at).await;
    sqlx::query("DELETE FROM attestations")
        .execute(&pool)
        .await
        .unwrap();

    let (status, body) = post(&state, raw.clone()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "E_ATTESTATION_MISSING");

    let missing = (StatusCode::BAD_REQUEST, "E_ATTESTATION_MISSING");
    let unavailable = (StatusCode::SERVICE_UNAVAILABLE, "E_LEVEL_UNAVAILABLE");
    for (proof, answer, (want, code)) in [
        (THEIRS, 0, missing),
        (THEIRS, 254, missing),
        (THEIRS, 255, unavailable),
        (THEIRS, 9, unavailable),
        // Otro programa ocupa el puerto y dice nivel 3 sin conocer la clave.
        (OURS, 3, unavailable),
    ] {
        let file = list_service("answers", proof, answer, l.account, l.created_at).await;
        let state = state.clone().with_levels(Some(file));
        let (status, body) = post(&state, raw.clone()).await;
        assert_eq!((status, &body["error"]["code"]), (want, &code.into()));
    }
    let closed = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        list_file("closed", listener.local_addr().unwrap().port())
    };
    let absent = closed.with_file_name("levels-absent");
    for file in [closed, absent] {
        let (status, _) = post(&state.clone().with_levels(Some(file)), raw.clone()).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    }

    let file = list_service("accepts", THEIRS, 3, l.account, l.created_at).await;
    let (status, _) = post(&state.with_levels(Some(file)), raw).await;
    assert_eq!(status, StatusCode::CREATED);
}

/// Con una atestación de nivel 3 vigente, lo que cuenta es lo que diga la lista. El perfil
/// lleva imagen, que exige nivel 2.
#[sqlx::test]
async fn the_public_list_wins_over_an_attestation(pool: PgPool) {
    let key = test_key(1);
    let account = key.verifying_key().to_bytes();
    let at = social_core::vectors::T0;
    sqlx::query(
        "INSERT INTO attestations (account, valid_from, expires_at, level) VALUES ($1, $2, $3, 3)",
    )
    .bind(&account[..])
    .bind(at)
    .bind(at + 86_400)
    .execute(&pool)
    .await
    .unwrap();
    let mut content = std::collections::BTreeMap::new();
    content.insert("name".to_owned(), Json::from("Ana"));
    content.insert("avatar".to_owned(), Json::from(social_core::vectors::CID));
    let raw = social_core::UnsignedEvent {
        account,
        signer: account,
        created_at: at,
        kind: "account.profile".to_owned(),
        tags: Vec::new(),
        content,
    }
    .sign(&key)
    .expect("sign")
    .to_canonical_vec();
    let state = AppState::new(pool.clone(), Keys::default()).with_clock(move || at);
    // Nivel 1; conocida y sin nivel, como una llave que se cambió por otra.
    for (answer, code) in [(1, "E_LEVEL_INSUFFICIENT"), (0, "E_ATTESTATION_MISSING")] {
        let file = list_service("wins", THEIRS, answer, account, at).await;
        let (_, body) = post(&state.clone().with_levels(Some(file)), raw.clone()).await;
        assert_eq!(body["error"]["code"], code, "{body}");
    }
    // La lista no la conoce: cuenta la atestación.
    let file = list_service("wins", THEIRS, 254, account, at).await;
    let (status, body) = post(&state.with_levels(Some(file)), raw).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
}

async fn get(state: &AppState, id: &str) -> (StatusCode, Vec<u8>) {
    let req = Request::builder()
        .uri(format!("/v1/events/{id}"))
        .body(Body::empty())
        .unwrap();
    let res = app(state.clone()).oneshot(req).await.unwrap();
    assert_eq!(res.headers()["content-type"], "application/json");
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, bytes.to_vec())
}

/// Un evento se sirve con sus bytes exactos, y deja de servirse al borrarlo.
#[sqlx::test]
async fn an_event_is_served_as_it_was_received(pool: PgPool) {
    let s = suite("validation.json");
    let vector = &list(&s, "valid")[0];
    let raw = field(vector, "event");
    let state = vector_state(&pool, created_at(raw)).await;
    let (status, body) = post(&state, raw.to_owned()).await;
    assert_eq!(status, StatusCode::CREATED);
    let id = body["id"].as_str().unwrap();
    assert_eq!(get(&state, id).await, (StatusCode::OK, raw.into()));

    let not_found = |(status, body): (StatusCode, Vec<u8>)| {
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body["error"]["code"], "E_NOT_FOUND");
    };
    not_found(get(&state, &"0".repeat(64)).await);
    not_found(get(&state, "no-es-hexadecimal").await);
    sqlx::query("UPDATE events SET deleted_at = now()")
        .execute(&pool)
        .await
        .unwrap();
    not_found(get(&state, id).await);
}
