//! El buzón de las invitaciones: lo que deja quien invita y recoge el invitado.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use common::*;
use social_core::list::{INVITE_VALIDITY, MARK};
use social_core::{Invite, InviteCode, PARCEL_LEN, encode_key, offer_from_root};
use social_registry::{Kept, serve_entrance};
use sqlx::PgPool;
use tokio::net::TcpListener;
use tokio::sync::watch;

#[sqlx::test]
async fn an_invitation_waits_for_its_guest(pool: PgPool) {
    let list = Arc::new(node(&pool, WITNESS));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let time = Arc::new(AtomicI64::new(T0 + 60));
    let clock = Arc::clone(&time);
    // Con el portero cerrado también funciona: el buzón no es parte de la lista.
    tokio::spawn(serve_entrance(
        listener,
        Arc::clone(&list),
        watch::channel(None).1,
        Arc::new(move || clock.load(Ordering::Relaxed)),
    ));

    let offer = offer_from_root(&key(ROOT), T0 + 60, None).unwrap();
    let path = |code: &InviteCode| format!("/v1/invites/{}", encode_key(&code.box_id().unwrap()));
    let mine = path(&offer.code);
    let missing = http(addr, "GET", &mine, b"").await;
    assert_eq!(code(&missing), (404, "E_NOT_FOUND".to_owned()));
    // Dejarlo dos veces, por si se cortó la conexión, da lo mismo.
    for _ in 0..2 {
        let left = http(addr, "PUT", &mine, &offer.parcel).await;
        assert_eq!(left, (204, vec![]));
    }
    // Nadie lo cambia por otro.
    let other = offer_from_root(&key(ROOT), T0 + 60, None).unwrap();
    let answer = http(addr, "PUT", &mine, &other.parcel).await;
    assert_eq!(code(&answer), (409, "E_BOX_TAKEN".to_owned()));

    // El invitado lo recoge con su código, y puede repetir.
    let guest = InviteCode::from_text(std::str::from_utf8(offer.code.to_text().expose()).unwrap());
    let guest = guest.unwrap();
    for _ in 0..2 {
        let (status, parcel) = http(addr, "GET", &path(&guest), b"").await;
        assert_eq!(status, 200);
        let invite = Invite::open(&guest, &parcel).unwrap();
        assert_eq!(invite.expires_at, T0 + 60 + INVITE_VALIDITY);
    }

    // Sigue ahí hasta que vence, y se borra poco después.
    time.store(T0 + 60 + INVITE_VALIDITY, Ordering::Relaxed);
    assert_eq!(http(addr, "GET", &mine, b"").await.0, 200);
    assert_eq!(
        list.drop_old_parcels(T0 + INVITE_VALIDITY).await.unwrap(),
        0
    );
    // Con un margen, por si el reloj de quien invita iba adelantado.
    let gone = T0 + INVITE_VALIDITY + 2 * MARK;
    time.store(gone - 1, Ordering::Relaxed);
    assert_eq!(http(addr, "GET", &mine, b"").await.0, 200);
    time.store(gone, Ordering::Relaxed);
    assert_eq!(http(addr, "GET", &mine, b"").await.0, 404);
    assert_eq!(list.drop_old_parcels(gone).await.unwrap(), 1);
}

#[sqlx::test]
async fn what_is_not_a_parcel_is_refused(pool: PgPool) {
    let list = Arc::new(node(&pool, WITNESS));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(serve_entrance(
        listener,
        list,
        watch::channel(None).1,
        fixed(T0),
    ));
    let good = format!("/v1/invites/{}", encode_key(&[7; 32]));
    let upper = format!("/v1/invites/{}", "AB".repeat(32));
    let parcel = vec![1; PARCEL_LEN];
    let long = vec![1; PARCEL_LEN + 1];
    for (method, path, body, expected) in [
        ("PUT", &good, &parcel[1..], (400, "E_PARCEL_SIZE")),
        ("PUT", &good, &long[..], (400, "E_PARCEL_SIZE")),
        ("PUT", &upper, &parcel[..], (404, "E_NOT_FOUND")),
        ("GET", &upper, b"", (404, "E_NOT_FOUND")),
        ("GET", &good, b"", (404, "E_NOT_FOUND")),
        ("POST", &good, b"", (405, "E_METHOD_NOT_ALLOWED")),
    ] {
        let answer = http(addr, method, path, body).await;
        assert_eq!(code(&answer), (expected.0, expected.1.to_owned()));
    }
}

/// El tope es exacto aunque lleguen a la vez, y lo guardado no se pierde para hacer sitio.
#[sqlx::test]
async fn it_never_holds_more_than_its_limit(pool: PgPool) {
    let list = Arc::new(node(&pool, WITNESS));
    let parcel = Arc::new(vec![1; PARCEL_LEN]);
    let mut all = tokio::task::JoinSet::new();
    for n in 0..8 {
        let (list, parcel) = (Arc::clone(&list), Arc::clone(&parcel));
        all.spawn(async move { list.keep_parcel(&[n; 32], &parcel, T0, Some(3)).await });
    }
    let kept = all.join_all().await;
    let count = |what| kept.iter().filter(|k| *k.as_ref().unwrap() == what).count();
    assert_eq!((count(Kept::Stored), count(Kept::Full)), (3, 5));

    // Las del responsable entran igual.
    let own = list.keep_parcel(&[9; 32], &parcel, T0, None).await.unwrap();
    assert_eq!(own, Kept::Stored);
    // Lo vencido deja sitio.
    let later = T0 + INVITE_VALIDITY + 2 * MARK;
    let new = list.keep_parcel(&[10; 32], &parcel, later, Some(3)).await;
    assert_eq!(new.unwrap(), Kept::Stored);
}
