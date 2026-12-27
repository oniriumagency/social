//! Invitar y ser invitado, con pruebas anónimas de verdad y personas inventadas (F1-T30).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::sync::Arc;

use common::*;
use social_core::kinds::DAY;
use social_core::list::{Group, INVITE_VALIDITY, next_mark};
use social_core::vectors_list::MemoryListContext;
use social_core::{AccountSecret, Invite, Offer, offer_from_root};
use social_registry::{Membership, Registry, RegistryError};
use sqlx::PgPool;

fn code<T: std::fmt::Debug>(result: Result<T, RegistryError>) -> &'static str {
    result.unwrap_err().code()
}

fn app() -> MemoryListContext {
    MemoryListContext {
        invite_root_key: pk(ROOT),
        witness_sets: [(1, vec![pk(WITNESS)])].into(),
        ..Default::default()
    }
}

fn someone() -> AccountSecret {
    AccountSecret::generate().unwrap()
}

/// La entrada con que `who` usa la invitación.
fn enroll(who: &AccountSecret, offer: &Offer, now: i64) -> Vec<u8> {
    let invite = Invite::open(&offer.code, &offer.parcel).unwrap();
    who.enroll_entry(&app(), &offer.code, &invite, now).unwrap()
}

async fn cut(node: &Registry, group: Group, now: i64) -> Vec<u8> {
    confirmed(node.propose_cut(group, now).await.unwrap().unwrap())
}

#[sqlx::test]
async fn a_guest_invites_and_the_invitation_lasts_seven_days(pool: PgPool) {
    let node = node_with(&pool, &[WITNESS], Arc::new(Membership), WITNESS);
    let guests: Vec<_> = (0..20).map(|_| someone()).collect();
    for guest in &guests {
        let offer = offer_from_root(&key(ROOT), T0, None).unwrap();
        accept(&node, &enroll(guest, &offer, T0), T0).await;
    }
    let made = next_mark(T0) + 60;
    let inviters = cut(&node, Group::Inviters, made).await;

    let ana = &guests[4];
    let offer = |slot, share| ana.offer_invite(&app(), &inviters, made, slot, share);
    let (first, again) = (offer(0, true).unwrap(), offer(0, false).unwrap());
    // El invitado sabe quién dice invitarlo, solo si quiso decirlo.
    let from = |o: &Offer| Invite::open(&o.code, &o.parcel).unwrap().from;
    assert_eq!(from(&first), Some(ana.account().unwrap()));
    assert_eq!(from(&again), None);
    assert!(offer(10, false).is_err());

    // Casi 7 días después, con cortes nuevos cada 12 horas, la invitación sigue sirviendo.
    let mut now = made;
    let last = made + INVITE_VALIDITY - 60;
    while now + DAY < last {
        now += DAY;
        cut(&node, Group::Inviters, now).await;
    }
    let guest = someone();
    accept(&node, &enroll(&guest, &first, last), last).await;

    // La misma casilla o el mismo código no sirven dos veces.
    let other = enroll(&someone(), &again, last);
    assert_eq!(code(node.submit(&other, last).await), "E_CODE_USED");
    let other = enroll(&someone(), &first, last);
    assert_eq!(code(node.submit(&other, last).await), "E_CODE_USED");

    // Vencida, ni la app ni el nodo la admiten.
    let late = offer(1, false).unwrap();
    let invite = Invite::open(&late.code, &late.parcel).unwrap();
    let expired = made + INVITE_VALIDITY;
    let refused = someone().enroll_entry(&app(), &late.code, &invite, expired);
    assert!(
        refused
            .unwrap_err()
            .to_string()
            .starts_with("E_ENTRY_WINDOW")
    );
    let raw = enroll(&someone(), &late, last);
    assert_eq!(code(node.submit(&raw, expired).await), "E_ENTRY_WINDOW");

    // El invitado de un invitado entra en el nivel 2, pero no entre quienes invitan.
    let after = next_mark(last) + 2 * 6 * 3_600;
    let inviters = cut(&node, Group::Inviters, after).await;
    let refused = guest.offer_invite(&app(), &inviters, after, 0, false);
    assert!(
        refused
            .err()
            .unwrap()
            .to_string()
            .starts_with("E_CRYPTO_NOT_A_MEMBER")
    );
    let level2 = cut(&node, Group::Level2, after).await;
    assert!(guest.account_entry(&app(), &level2, after, None).is_ok());
}

/// Un código no sirve dos veces, ni bajo carrera (F1-T30).
#[sqlx::test]
async fn a_race_with_one_code_has_one_winner(pool: PgPool) {
    let node = Arc::new(node_with(&pool, &[WITNESS], Arc::new(Membership), WITNESS));
    let offer = offer_from_root(&key(ROOT), T0, None).unwrap();
    let tasks: Vec<_> = (0..6)
        .map(|_| {
            let (node, raw) = (Arc::clone(&node), enroll(&someone(), &offer, T0));
            tokio::spawn(async move { node.submit(&raw, T0).await })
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
}
