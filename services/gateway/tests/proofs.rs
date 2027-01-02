//! Los comprobantes que acompañan a cada página, para que la app no tenga que creerle a la
//! pasarela. El servicio de la lista es de mentira: contesta con la pregunta que oyó.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::collections::{BTreeMap, BTreeSet};

use axum::http::StatusCode;
use common::world::{Author, DAY, Gateway, about, say, sign};
use common::{list_entry, test_key};
use serde_json::Value;
use social_core::vectors::T0;
use social_core::{Json, UnsignedEvent};
use sqlx::PgPool;

const ZONE_PATH: &str = "/v1/feed?zone=z_3k9dq7m2x4pa";

/// Un permiso de Beto, firmado por su raíz, para el dispositivo `device`.
fn grant(beto: &Author, device: u8, at: i64) -> String {
    let caps = [
        "post.create",
        "post.delete",
        "post.repost",
        "account.profile",
    ];
    let content = BTreeMap::from([
        (
            "device".to_owned(),
            Json::from(hex::encode(test_key(device).verifying_key().to_bytes())),
        ),
        (
            "caps".to_owned(),
            Json::Array(caps.map(Json::from).to_vec()),
        ),
        ("expires_at".to_owned(), Json::Int(at + 90 * DAY)),
        ("label".to_owned(), Json::from("prueba")),
    ]);
    let event = UnsignedEvent {
        account: beto.account,
        signer: beto.account,
        created_at: at,
        kind: "device.grant".to_owned(),
        tags: Vec::new(),
        content,
    };
    let signed = event.sign(&test_key(200)).unwrap();
    String::from_utf8(signed.to_canonical_vec()).unwrap()
}

fn set(value: &Value) -> BTreeSet<&str> {
    let list = value.as_array().unwrap().iter();
    list.map(|v| v.as_str().unwrap()).collect()
}

#[sqlx::test]
async fn every_page_brings_who_signed_and_with_what_level(pool: PgPool) {
    let g = Gateway::new(pool).await;
    let beto = &g.beto;
    // Dos dispositivos. El de siempre renueva su permiso: cada evento lleva el que valía.
    let (old, other, new) = (
        grant(beto, 201, T0 - 100),
        grant(beto, 202, T0 - 90),
        grant(beto, 201, T0 - 50),
    );
    for raw in [&old, &other, &new] {
        g.send(raw).await.unwrap();
    }
    let second = Author {
        account: beto.account,
        device: test_key(202),
    };
    let first = g.send(&say(beto, T0 - 60, "hola", None)).await.unwrap();
    let entry = |at| list_entry(&beto.account, at);
    let feed = async |want_grants: &[&String], want_times: &[i64]| {
        let (status, page) = g.get(ZONE_PATH).await;
        assert_eq!(status, StatusCode::OK, "{page}");
        let grants = want_grants.iter().map(|g| g.as_str()).collect();
        assert_eq!(set(&page["proofs"]["grants"]), grants);
        let entries: Vec<String> = want_times.iter().map(|at| entry(*at)).collect();
        let entries = entries.iter().map(String::as_str).collect();
        assert_eq!(set(&page["proofs"]["entries"]), entries);
    };
    feed(&[&old], &[T0 - 60]).await;
    g.send(&say(&second, T0 - 40, "otra", None)).await.unwrap();
    feed(&[&old, &other], &[T0 - 60, T0 - 40]).await;
    // El perfil de quien escribe también va firmado.
    let name = BTreeMap::from([("name".to_owned(), Json::from("Beto"))]);
    let profile = sign(beto, "account.profile", T0 - 30, name);
    g.send(&profile).await.unwrap();
    feed(&[&old, &other, &new], &[T0 - 60, T0 - 40, T0 - 30]).await;

    // La cuenta: su perfil y su nivel de ahora.
    let account = format!("/v1/accounts/{}", hex::encode(beto.account));
    let (_, page) = g.get(&account).await;
    assert_eq!(page["level"], 2);
    assert_eq!(set(&page["proofs"]["grants"]), [new.as_str()].into());
    assert_eq!(
        set(&page["proofs"]["entries"]),
        [entry(T0).as_str(), entry(T0 - 30).as_str()].into()
    );
    let (_, page) = g.get(&format!("{account}/events")).await;
    assert_eq!(set(&page["proofs"]["grants"]).len(), 3);

    // La conversación, con la lápida de lo borrado.
    let reply = say(&second, T0 - 20, "respondo", Some((&first, &first)));
    g.send(&reply).await.unwrap();
    g.send(&about(beto, "post.delete", T0 - 10, &first))
        .await
        .unwrap();
    let page = g.thread(&first).await;
    assert_eq!(page["deleted"].as_array().unwrap().len(), 1);
    assert_eq!(
        set(&page["proofs"]["grants"]),
        [other.as_str(), new.as_str()].into()
    );
    let entries = [T0 - 30, T0 - 20, T0 - 10].map(entry);
    assert_eq!(
        set(&page["proofs"]["entries"]),
        entries.iter().map(String::as_str).collect()
    );
}

/// Sin la lista, una página sin comprobantes parecería vacía: se dice que no se pudo.
#[sqlx::test]
async fn without_the_list_there_is_no_page(pool: PgPool) {
    let mut g = Gateway::new(pool).await;
    let online = g.state.clone();
    g.state = online.clone().with_levels(None);
    // Una página sin nada no necesita demostrar nada.
    assert_eq!(g.status(ZONE_PATH).await, StatusCode::OK);
    g.state = online.clone();
    let id = g.send(&say(&g.beto, T0, "hola", None)).await.unwrap();
    g.state = online.with_levels(None);
    for uri in [
        ZONE_PATH.to_owned(),
        format!("/v1/events/{id}/thread"),
        format!("/v1/accounts/{}/events", hex::encode(g.beto.account)),
    ] {
        let (status, body) = g.get(&uri).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{uri}");
        assert_eq!(body["error"]["code"], "E_LEVEL_UNAVAILABLE");
    }
}
