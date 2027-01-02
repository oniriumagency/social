//! Permisos de dispositivo (F1-T05): `device.grant` y `device.revoke` por la ingesta.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::collections::BTreeMap;

use axum::http::StatusCode;
use serde_json::Value;
use social_core::Json;
use social_core::vectors::T0;
use social_crypto::SigningKey;
use social_gateway::limits::{Limiter, Limits};
use social_gateway::{AppState, Keys};
use sqlx::PgPool;

use common::{THEIRS, device_post, list_service, load_zones, post, test_key};

const DAY: i64 = 86_400;
/// `caps`, `granted_at`, `expires_at` y `revoked_at` de una fila.
type Row = (Vec<String>, i64, i64, Option<i64>);

fn public(key: &SigningKey) -> [u8; 32] {
    key.verifying_key().to_bytes()
}

fn signed(
    account: &SigningKey,
    signer: &SigningKey,
    kind: &str,
    at: i64,
    content: impl IntoIterator<Item = (&'static str, Json)>,
) -> Vec<u8> {
    social_core::UnsignedEvent {
        account: public(account),
        signer: public(signer),
        created_at: at,
        kind: kind.to_owned(),
        tags: Vec::new(),
        content: content
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect::<BTreeMap<_, _>>(),
    }
    .sign(signer)
    .expect("sign")
    .to_canonical_vec()
}

fn device(key: &SigningKey) -> (&'static str, Json) {
    ("device", Json::from(hex::encode(public(key)).as_str()))
}

fn grant(root: &SigningKey, to: &SigningKey, caps: &[&str], at: i64, expires_at: i64) -> Vec<u8> {
    let caps = Json::Array(caps.iter().map(|cap| Json::from(*cap)).collect());
    let content = [
        device(to),
        ("caps", caps),
        ("expires_at", Json::Int(expires_at)),
        ("label", Json::from("Navegador")),
    ];
    signed(root, root, "device.grant", at, content)
}

fn revoke(root: &SigningKey, of: &SigningKey, at: i64) -> Vec<u8> {
    signed(root, root, "device.revoke", at, [device(of)])
}

/// Pasarela con el catálogo inventado, en la que toda cuenta tiene nivel 2.
async fn gateway(pool: &PgPool) -> AppState {
    load_zones(pool).await;
    let levels = list_service(THEIRS, |_, _| 2).await;
    AppState::new(pool.clone(), Keys::default())
        .with_levels(Some(levels))
        // Prueban cada orden posible: son más permisos de los que nadie da en un día.
        .with_limiter(Limiter::new(
            Limits::parse("devices_day=10000").unwrap(),
            Vec::new(),
        ))
}

/// Envía un evento con el reloj del servidor en `now`.
async fn send(state: &AppState, now: i64, raw: Vec<u8>) -> (StatusCode, Value) {
    post(&state.clone().with_clock(move || now), raw).await
}

async fn accepted(state: &AppState, now: i64, raw: Vec<u8>) {
    let (status, body) = send(state, now, raw).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
}

async fn rejected(state: &AppState, now: i64, raw: Vec<u8>, code: &str) {
    let (status, body) = send(state, now, raw).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], code);
}

async fn rows(pool: &PgPool) -> Vec<Row> {
    sqlx::query_as(
        "SELECT caps, granted_at, expires_at, revoked_at FROM device_grants ORDER BY granted_at",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

#[sqlx::test]
async fn a_device_publishes_only_while_it_has_permission(pool: PgPool) {
    let state = gateway(&pool).await;
    let (root, phone) = (test_key(1), test_key(2));
    let write = |at| device_post(public(&root), &phone, at);

    rejected(&state, T0, write(T0), "E_DELEGATION_MISSING").await;
    accepted(
        &state,
        T0,
        grant(&root, &phone, &["post.create"], T0, T0 + DAY),
    )
    .await;
    accepted(&state, T0, write(T0)).await;
    accepted(&state, T0 + DAY - 1, write(T0 + DAY - 1)).await;
    rejected(&state, T0 + DAY, write(T0 + DAY), "E_DELEGATION_EXPIRED").await;

    // Renovar lo deja publicar otra vez.
    let again = T0 + 2 * DAY;
    accepted(
        &state,
        again,
        grant(&root, &phone, &["post.create"], again, again + DAY),
    )
    .await;
    accepted(&state, again, write(again)).await;
}

#[sqlx::test]
async fn a_revoked_device_stops_until_it_is_granted_again(pool: PgPool) {
    let state = gateway(&pool).await;
    let (root, phone, laptop) = (test_key(1), test_key(2), test_key(3));
    let end = T0 + 30 * DAY;
    for key in [&phone, &laptop] {
        accepted(&state, T0, grant(&root, key, &["post.create"], T0, end)).await;
    }
    // Una renovación anterior a la revocación tampoco la salva.
    accepted(
        &state,
        T0 + 50,
        grant(&root, &phone, &["post.create"], T0 + 50, end),
    )
    .await;
    accepted(&state, T0 + 100, revoke(&root, &phone, T0 + 100)).await;

    let write = |key, at| device_post(public(&root), key, at);
    rejected(
        &state,
        T0 + 100,
        write(&phone, T0 + 100),
        "E_DELEGATION_REVOKED",
    )
    .await;
    rejected(
        &state,
        T0 + DAY,
        write(&phone, T0 + DAY),
        "E_DELEGATION_REVOKED",
    )
    .await;
    // El otro equipo sigue igual, y lo firmado antes de la revocación vale (D-18).
    accepted(&state, T0 + 100, write(&laptop, T0 + 100)).await;
    accepted(&state, T0 + 100, write(&phone, T0 + 99)).await;

    let back = T0 + 200;
    accepted(
        &state,
        back,
        grant(&root, &phone, &["post.create"], back, end),
    )
    .await;
    accepted(&state, back, write(&phone, back)).await;
    rejected(
        &state,
        back,
        write(&phone, back - 1),
        "E_DELEGATION_REVOKED",
    )
    .await;
}

#[sqlx::test]
async fn a_permission_covers_only_its_kinds_and_its_account(pool: PgPool) {
    let state = gateway(&pool).await;
    let (root, phone, other) = (test_key(1), test_key(2), test_key(3));
    let end = T0 + DAY;
    accepted(&state, T0, grant(&root, &phone, &["reaction.set"], T0, end)).await;
    let write = |account| device_post(public(account), &phone, T0);
    rejected(&state, T0, write(&root), "E_DELEGATION_SCOPE").await;
    rejected(&state, T0, write(&other), "E_DELEGATION_MISSING").await;

    // Ni el propio dispositivo ni otra cuenta tocan los permisos.
    let own = signed(&root, &phone, "device.revoke", T0, [device(&phone)]);
    rejected(&state, T0, own, "E_SIGNER_ROLE").await;
    accepted(&state, T0, revoke(&other, &phone, T0)).await;
    let caps = vec!["reaction.set".to_owned()];
    assert_eq!(rows(&pool).await, [(caps, T0, end, None)]);
}

/// Los eventos pueden llegar en cualquier orden y repetidos: el resultado es el mismo.
#[sqlx::test]
async fn the_order_of_arrival_does_not_matter(pool: PgPool) {
    let state = gateway(&pool).await;
    let (root, phone, laptop) = (test_key(1), test_key(2), test_key(3));
    let (long, short) = (T0 + 9 * DAY, T0 + DAY);
    let events = [
        grant(&root, &phone, &["post.create", "reaction.set"], T0, long),
        grant(&root, &phone, &["follow.set", "post.create"], T0, short),
        revoke(&root, &phone, T0 + 10),
        revoke(&root, &phone, T0 + 20),
        grant(&root, &phone, &["post.create"], T0 + 20, long),
        grant(&root, &phone, &["post.create"], T0 + 21, long),
        revoke(&root, &laptop, T0 + 30),
    ];
    let caps = || vec!["post.create".to_owned()];
    let expected = [
        // Dos permisos del mismo segundo: solo lo que dan los dos.
        (caps(), T0, short, Some(T0 + 10)),
        // Permiso y revocación del mismo segundo: gana la revocación.
        (caps(), T0 + 20, long, Some(T0 + 20)),
        (caps(), T0 + 21, long, None),
    ];
    let n = events.len();
    for round in 0..2 * n {
        // Todas las rotaciones, del derecho y del revés.
        let mut order: Vec<usize> = (0..n).map(|i| (i + round) % n).collect();
        if round >= n {
            order.reverse();
        }
        for &i in &order {
            accepted(&state, T0, events[i].clone()).await;
        }
        for &i in &order {
            let (status, _) = send(&state, T0, events[i].clone()).await;
            assert_eq!(status, StatusCode::OK, "already there");
        }
        assert_eq!(rows(&pool).await, expected, "order {order:?}");
        sqlx::query("TRUNCATE device_grants, events CASCADE")
            .execute(&pool)
            .await
            .unwrap();
    }
}

/// Un permiso y su revocación a la vez: nunca queda un permiso sin revocar.
#[sqlx::test]
async fn a_grant_and_its_revocation_at_once_end_revoked(pool: PgPool) {
    let state = gateway(&pool).await;
    let (root, phone) = (test_key(1), test_key(2));
    for i in 0..40 {
        let at = T0 + i;
        let give = grant(&root, &phone, &["post.create"], at, T0 + DAY);
        let take = revoke(&root, &phone, at);
        tokio::join!(accepted(&state, T0, give), accepted(&state, T0, take));
    }
    let rows = rows(&pool).await;
    assert_eq!(rows.len(), 40);
    for (_, granted_at, _, revoked_at) in rows {
        assert_eq!(revoked_at, Some(granted_at));
    }
}

/// Si no se puede anotar el permiso, tampoco se guarda el evento: reenviarlo lo arregla.
#[sqlx::test]
async fn an_event_is_not_stored_without_its_permission(pool: PgPool) {
    let state = gateway(&pool).await;
    let (root, phone) = (test_key(1), test_key(2));
    let event = grant(&root, &phone, &["post.create"], T0, T0 + DAY);
    let rename = |from, to| sqlx::AssertSqlSafe(format!("ALTER TABLE {from} RENAME TO {to}"));
    sqlx::query(rename("device_grants", "gone"))
        .execute(&pool)
        .await
        .unwrap();
    let (status, _) = send(&state, T0, event.clone()).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    sqlx::query(rename("gone", "device_grants"))
        .execute(&pool)
        .await
        .unwrap();
    accepted(&state, T0, event).await;
    assert_eq!(rows(&pool).await.len(), 1);
}

#[sqlx::test]
async fn giving_permissions_never_stops_taking_one_away(pool: PgPool) {
    let state = gateway(&pool).await.with_limiter(Limiter::new(
        Limits::parse("devices_day=1").unwrap(),
        Vec::new(),
    ));
    let (root, device) = (test_key(1), test_key(2));
    let give = |at| grant(&root, &device, &["post.create"], at, T0 + DAY);
    accepted(&state, T0, give(T0)).await;
    let (status, body) = send(&state, T0, give(T0 + 1)).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    accepted(&state, T0, revoke(&root, &device, T0 + 2)).await;
}
