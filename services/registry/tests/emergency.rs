//! La llave de emergencia, desde la petición de un nodo hasta que la lista cambia.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::*;
use emergency_key::{EMERGENCY as PAPER, from_text, to_text};
use sqlx::PgPool;

/// Lo que hace la herramienta sin conexión, con la llave leída de su texto.
fn sign_offline(request: &[u8]) -> Vec<u8> {
    let key = from_text(&PAPER, &to_text(&PAPER, &key(EMERGENCY))).unwrap();
    let request = emergency_key::read_request(request).unwrap();
    emergency_key::sign(&request, &key).unwrap()
}

/// Se dañó el equipo del testigo: otro nodo que tiene la lista pide el cambio.
#[sqlx::test]
async fn a_lost_witness_is_replaced(pool: PgPool) {
    let list = node(&pool, WITNESS);
    let kept = accept(&list, &invite(100, "a", T0), T0).await;
    let list = node(&pool, NEW_WITNESS);
    let refused = list.emergency_request(&[pk(NEW_WITNESS)], 3).await;
    assert_eq!(refused.unwrap_err().code(), "E_WITNESS_SET_UNKNOWN");

    let request = list.emergency_request(&[pk(NEW_WITNESS)], 2).await.unwrap();
    // Sin firmar no vale.
    assert!(list.apply_emergency(&request, T0).await.is_err());
    let signed = sign_offline(&request);
    assert!(list.apply_emergency(&signed, T0).await.unwrap());
    assert!(!list.apply_emergency(&signed, T0).await.unwrap());
    assert_eq!(list.witnesses().await.unwrap(), (2, vec![pk(NEW_WITNESS)]));
    assert_eq!(list.ids().await.unwrap(), vec![id_of(&kept)]);
    // Y se puede seguir.
    accept(&list, &invite(101, "b", T0), T0).await;
}

/// Robaron el equipo y el ladrón ya nombró a otro: se sustituye su cambio, y lo que
/// confirmó después no se conserva.
#[sqlx::test]
async fn a_change_by_a_thief_is_replaced(pool: PgPool) {
    let stolen = node(&pool, WITNESS);
    let kept = accept(&stolen, &invite(100, "a", T0), T0).await;
    let set = stolen.propose_witness_set(&[pk(THIEF)], T0).await.unwrap();
    confirmed(set);
    accept(&node(&pool, THIEF), &invite(101, "b", T0), T0).await;

    let list = node(&pool, NEW_WITNESS);
    let request = list.emergency_request(&[pk(NEW_WITNESS)], 2).await.unwrap();
    let signed = sign_offline(&request);
    let ids = vec![id_of(&kept)];
    assert!(list.apply_emergency(&signed, T0).await.unwrap());
    assert_eq!(list.witnesses().await.unwrap(), (2, vec![pk(NEW_WITNESS)]));
    assert_eq!(list.ids().await.unwrap(), ids);
}
