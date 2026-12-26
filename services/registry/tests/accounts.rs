//! El alta anónima con pruebas de verdad y 20 personas inventadas (ADR-030, ADR-041).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::sync::Arc;

use common::*;
use social_core::Json;
use social_core::list::{Group, next_mark};
use social_crypto::{MembershipIdentity, SecretKey32};
use social_registry::{Membership, Registry, RegistryError};
use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};

const PEOPLE: u8 = 20;

fn person(n: u8) -> MembershipIdentity {
    MembershipIdentity::new(SecretKey32::from_bytes([n + 1; 32]))
}

fn code<T: std::fmt::Debug>(result: Result<T, RegistryError>) -> &'static str {
    result.unwrap_err().code()
}

/// Un nodo con 20 personas inscritas.
struct World {
    node: Arc<Registry>,
    /// Lo confirmado hasta ahora.
    raws: Vec<Vec<u8>>,
    /// El corte de nivel 2 y sus compromisos, en su orden.
    cut: [u8; 32],
    members: Vec<[u8; 32]>,
    now: i64,
}

async fn world(pool: &PgPool) -> World {
    let node = Arc::new(node_with(pool, &[WITNESS], Arc::new(Membership), WITNESS));
    let mut raws = Vec::new();
    let mut members = Vec::new();
    for n in 0..PEOPLE {
        let commitment = person(n).commitment();
        let raw = invite_commitment(100 + u32::from(n), &commitment, T0);
        raws.push(accept(&node, &raw, T0).await);
        members.push(commitment);
    }
    members.sort_unstable();
    let now = next_mark(T0) + 60;
    let cut = confirmed(node.propose_cut(Group::Level2, now).await.unwrap().unwrap());
    let id = id_of(&cut);
    raws.push(cut);
    World {
        node,
        raws,
        cut: id,
        members,
        now,
    }
}

impl World {
    /// El alta de la cuenta `account` con la identidad de `n`.
    fn account(&self, n: u8, account: u32) -> Vec<u8> {
        let a = Acct {
            account,
            ..alice(self.cut, self.now)
        };
        let scope = format!("social/v1/acct/0/epoch/{}", a.epoch);
        let who = person(n);
        account_with(&a, &who.code(scope.as_bytes()), |id| {
            let made = who.prove(&self.members, scope.as_bytes(), id).unwrap();
            Some(made.proof)
        })
    }
}

/// La misma entrada con otra prueba. Su identificador no cambia.
fn with_proof(raw: &[u8], proof: &[u8]) -> Vec<u8> {
    let Json::Object(mut o) = Json::parse(raw).unwrap() else {
        panic!("entrada");
    };
    o.insert("proof".to_owned(), hx(proof));
    Json::Object(o).to_canonical_vec()
}

fn proof_of(raw: &[u8]) -> Vec<u8> {
    let Json::Object(o) = Json::parse(raw).unwrap() else {
        panic!("entrada");
    };
    hex::decode(o["proof"].as_str().unwrap()).unwrap()
}

#[sqlx::test]
async fn someone_on_the_list_gets_one_account(o: PgPoolOptions, options: PgConnectOptions) {
    let pool = o.connect_with(options.clone()).await.unwrap();
    let w = world(&pool).await;
    let (first, second) = (w.account(3, ALICE), w.account(3, BOB));

    // La prueba de otra alta no sirve para esta, ni una estropeada.
    let lent = with_proof(&first, &proof_of(&second));
    assert_eq!(code(w.node.submit(&lent, w.now).await), "E_PROOF_INVALID");
    let broken = with_proof(&first, &[7; 100]);
    assert_eq!(code(w.node.submit(&broken, w.now).await), "E_PROOF_INVALID");
    // Quien no está en la lista no puede ni hacer la prueba.
    let outside = person(PEOPLE + 1).prove(&w.members, b"x", b"y");
    assert!(outside.is_err());

    // La copia mala no estropea el identificador: la buena entra después.
    let raw = accept(&w.node, &first, w.now).await;
    let starts = alice(w.cut, w.now).valid_from;
    let level = w.node.level(&pk(ALICE), starts).await.unwrap();
    assert_eq!(level, Some(2));
    // La misma persona no saca otra cuenta. Otra persona, sí.
    assert_eq!(code(w.node.submit(&second, w.now).await), "E_CODE_USED");
    accept(&w.node, &w.account(4, BOB), w.now).await;

    // Otro nodo hace las mismas comprobaciones, aunque lo haya firmado el testigo.
    let other = peer_real(&options).await;
    for raw in &w.raws {
        other.import(raw, w.now).await.unwrap();
    }
    let forged = with_proof(&raw, &[7; 100]);
    assert_eq!(code(other.import(&forged, w.now).await), "E_PROOF_INVALID");
    assert!(other.import(&raw, w.now).await.unwrap());
}

async fn peer_real(options: &PgConnectOptions) -> Registry {
    let pool = peer_pool(options, "otro").await;
    node_with(&pool, &[WITNESS], Arc::new(Membership), THIEF)
}

/// El criterio de F1-T29: dos altas con la misma identidad a la vez, y solo queda una.
#[sqlx::test]
async fn a_race_with_one_identity_has_one_winner(pool: PgPool) {
    let w = world(&pool).await;
    let tasks: Vec<_> = (0..6)
        .map(|i| {
            let (node, raw, now) = (Arc::clone(&w.node), w.account(5, ALICE + i), w.now);
            tokio::spawn(async move { node.submit(&raw, now).await })
        })
        .collect();
    let mut winners = 0;
    for task in tasks {
        match task.await.unwrap() {
            Ok(_) => winners += 1,
            Err(e) => assert_eq!(e.code(), "E_CODE_USED"),
        }
    }
    assert_eq!(winners, 1);
    assert_eq!(w.node.ids().await.unwrap().len(), w.raws.len() + 1);
}
