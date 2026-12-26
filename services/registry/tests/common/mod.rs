//! Lista de prueba. Llaves, compromisos y pruebas sintéticos.
//!
//! El sistema de pruebas llega con F1-T29. Aquí lo sustituye [`TestProofs`], que solo
//! existe en las pruebas: el crate solo ofrece `NoProofs`, que lo rechaza todo.

// Cada archivo de pruebas usa una parte.
#![allow(dead_code)]

use std::sync::Arc;

use social_core::Json;
use social_core::kinds::DAY;
use social_core::list::{MARK, ProofStatement, invite_grant_digest, invite_root_code, next_mark};
use social_crypto::{SecretKey32, SigningKey, sha256};
use social_registry::{Genesis, ProofSystem, Registry};
use sqlx::PgPool;
use sqlx::postgres::PgConnectOptions;

/// Hora fija de partida: 17 días después de empezar la época 115.
pub const T0: i64 = 82_871 * MARK;

pub const ROOT: u32 = 1;
pub const EMERGENCY: u32 = 2;
pub const WITNESS: u32 = 3;
pub const NEW_WITNESS: u32 = 4;
pub const THIEF: u32 = 5;
pub const ALICE: u32 = 1_000;
pub const ALICE_NEW: u32 = 1_001;
pub const BOB: u32 = 1_002;

pub struct TestProofs;

pub fn element(label: &str) -> [u8; 32] {
    let mut e = sha256(label.as_bytes());
    e[0] &= 0x0f;
    e
}

pub fn proof_for(signal: &[u8; 32]) -> Vec<u8> {
    sha256(&[b"prueba", &signal[..]].concat()).to_vec()
}

impl ProofSystem for TestProofs {
    fn root(&self, commitments: &[[u8; 32]]) -> Option<[u8; 32]> {
        Some(element(&hex::encode(commitments.concat())))
    }
    fn verify(&self, statement: &ProofStatement, _: &[u8; 32], proof: &[u8]) -> bool {
        proof == proof_for(&statement.signal)
    }
    fn available(&self) -> bool {
        true
    }
}

pub fn key(n: u32) -> SigningKey {
    let mut seed = [7u8; 32];
    seed[..4].copy_from_slice(&n.to_be_bytes());
    SigningKey::from_seed(&SecretKey32::from_bytes(seed))
}

pub fn pk(n: u32) -> [u8; 32] {
    key(n).verifying_key().to_bytes()
}

pub fn hx(bytes: &[u8]) -> Json {
    hex::encode(bytes).into()
}

pub fn obj(fields: Vec<(&str, Json)>) -> Json {
    Json::Object(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

/// Entrada con las firmas dadas, cada una como (llave, mensaje); `None` firma `id`.
pub fn entry(class: &str, body: Json, signers: &[(u32, Option<[u8; 32]>)], prove: bool) -> Vec<u8> {
    let id = sha256(
        &Json::Array(vec!["social/list/v1".into(), class.into(), body.clone()]).to_canonical_vec(),
    );
    let sigs = signers
        .iter()
        .map(|(n, message)| hx(&key(*n).sign(&message.unwrap_or(id)).to_bytes()))
        .collect();
    let mut fields = vec![
        ("v", Json::Int(1)),
        ("id", hx(&id)),
        ("class", class.into()),
        ("body", body),
        ("sigs", Json::Array(sigs)),
    ];
    if prove {
        fields.push(("proof", hx(&proof_for(&id))));
    }
    obj(fields).to_canonical_vec()
}

/// La entrada sin uno de sus campos de envoltura.
pub fn without(raw: &[u8], field: &str) -> Vec<u8> {
    let Json::Object(mut o) = Json::parse(raw).unwrap() else {
        panic!("entrada");
    };
    assert!(o.remove(field).is_some());
    Json::Object(o).to_canonical_vec()
}

pub fn id_of(raw: &[u8]) -> [u8; 32] {
    let Json::Object(o) = Json::parse(raw).unwrap() else {
        panic!("entrada");
    };
    let id = hex::decode(o["id"].as_str().unwrap()).unwrap();
    id.try_into().unwrap()
}

pub fn invite(invite_key: u32, commitment: &str, now: i64) -> Vec<u8> {
    let expires_at = now + DAY;
    let k = pk(invite_key);
    let body = obj(vec![
        ("invite_key", hx(&k)),
        ("invite_expires_at", Json::Int(expires_at)),
        ("code", hx(&invite_root_code(&k))),
        ("commitment", hx(&element(commitment))),
        ("valid_from", Json::Int(next_mark(now))),
    ]);
    let grant = invite_grant_digest(&k, expires_at);
    let signers = [(invite_key, None), (ROOT, Some(grant))];
    entry("enroll.invite_root", body, &signers, false)
}

pub fn node_with(pool: &PgPool, set: &[u32], proofs: Arc<dyn ProofSystem>, me: u32) -> Registry {
    let genesis = Genesis {
        invite_root_key: pk(ROOT),
        emergency_key: pk(EMERGENCY),
        witnesses: set.iter().map(|w| pk(*w)).collect(),
    };
    Registry::new(pool.clone(), genesis, proofs, Some(key(me)))
}

/// Nodo con la llave `me`. Solo firma si es testigo del conjunto vigente.
pub fn node(pool: &PgPool, me: u32) -> Registry {
    node_with(pool, &[WITNESS], Arc::new(TestProofs), me)
}

/// Lista vacía para otro nodo, en un esquema propio de la base de la prueba.
pub async fn peer(options: &PgConnectOptions, schema: &'static str, me: u32) -> Registry {
    peer_with(options, schema, &[WITNESS], me).await
}

pub async fn peer_with(
    options: &PgConnectOptions,
    schema: &'static str,
    set: &[u32],
    me: u32,
) -> Registry {
    let admin = PgPool::connect_with(options.clone()).await.unwrap();
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema}")))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
    let options = options.clone().options([("search_path", schema)]);
    let pool = PgPool::connect_with(options).await.unwrap();
    social_registry::MIGRATOR.run(&pool).await.unwrap();
    node_with(&pool, set, Arc::new(TestProofs), me)
}
