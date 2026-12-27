//! Lo que ve la app: inscribirse y crear una cuenta por HTTP, con un nodo completo y
//! pruebas anónimas de verdad.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

use common::*;
use social_core::list::{Body, Group, check_entry, last_mark, next_mark};
use social_core::vectors_list::MemoryListContext;
use social_core::{
    AccountSecret, Invite, account_wait, check_confirmed_account, check_confirmed_enrollment,
    check_offered_cut, encode_key, offer_from_root,
};
use social_registry::node::{MAX_NEW_ENTRY, Node, NodeConfig};
use social_registry::{Membership, Registry, serve_entrance};
use sqlx::PgPool;
use tokio::net::TcpListener;
use tokio::sync::watch;

const ENTRIES: &str = "/v1/list/entries";
const CUT: &str = "/v1/list/cuts/level2";

#[sqlx::test]
async fn a_person_joins_and_gets_an_account(pool: PgPool) {
    let list = Arc::new(node_with(&pool, &[WITNESS], Arc::new(Membership), WITNESS));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (current, node) = watch::channel(None);
    tokio::spawn(serve_entrance(listener, Arc::clone(&list), node, fixed(T0)));

    let people: Vec<_> = (0..20)
        .map(|_| AccountSecret::generate().unwrap())
        .collect();
    let join = |n: usize| {
        let commitment = people[n].membership().unwrap().commitment();
        invite_commitment(100 + u32::try_from(n).unwrap(), &commitment, T0)
    };
    // Con el portero cerrado, vale repetir más tarde.
    let answer = http(addr, "POST", ENTRIES, &join(0)).await;
    assert_eq!(code(&answer), (503, "E_NODE_BEHIND".to_owned()));

    let time = Arc::new(AtomicI64::new(T0));
    current.send_replace(Some(start(&list, &time).await));

    let first = http(addr, "POST", ENTRIES, &join(0)).await;
    assert_eq!(first.0, 200);
    assert_eq!(id_of(&first.1), id_of(&join(0)));
    // Repetir devuelve lo mismo.
    assert_eq!(http(addr, "POST", ENTRIES, &join(0)).await, first);
    for n in 1..20 {
        assert_eq!(http(addr, "POST", ENTRIES, &join(n)).await.0, 200);
    }
    let answer = http(addr, "GET", CUT, b"").await;
    assert_eq!(code(&answer), (404, "E_NOT_FOUND".to_owned()));

    // A la hora fija, el nodo publica el corte y la app hace con él lo mismo que en la web.
    let app = MemoryListContext {
        witness_sets: [(1, vec![pk(WITNESS)])].into(),
        ..Default::default()
    };
    let now = next_mark(T0) + 60;
    time.store(now, Ordering::Relaxed);
    let cut = cut_of(addr, now, &app).await;
    let me = &people[7];
    let account = me.account().unwrap();
    let sent = me.account_entry(&app, &cut, now, None).unwrap();
    let (status, answer) = http(addr, "POST", ENTRIES, &sent).await;
    assert_eq!(status, 200);
    let first = check_confirmed_account(&sent, &answer, &app).unwrap();
    assert_eq!((first.level, first.account), (2, account));
    assert_eq!(
        list.level(&account, first.valid_from).await.unwrap(),
        Some(2)
    );

    // La misma persona, con una prueba buena, no saca otra cuenta.
    let a = Acct {
        account: BOB,
        ..alice(id_of(&cut), now)
    };
    let scope = format!("social/v1/acct/0/epoch/{}", a.epoch);
    let entry = check_entry(&cut, &app).unwrap();
    let Body::Cut(members) = entry.body() else {
        panic!("no es un corte");
    };
    let identity = me.membership().unwrap();
    let double = account_with(&a, &first.code, |id| {
        let made = identity.prove(&members.commitments, scope.as_bytes(), id);
        Some(made.unwrap().proof)
    });
    let answer = http(addr, "POST", ENTRIES, &double).await;
    assert_eq!(code(&answer), (400, "E_CODE_USED".to_owned()));

    // Días después la misma persona renueva, y vuelve a tener el nivel 2 por delante. El corte
    // de entonces ya no sirve. Aunque nadie más se haya inscrito, el nodo publica otro.
    let later = now + 6 * 86_400;
    time.store(later, Ordering::Relaxed);
    let stale = me.account_entry(&app, &cut, later, None).unwrap_err();
    assert!(stale.to_string().starts_with("E_CUT_STALE"));
    let cut = cut_of(addr, later, &app).await;
    let sent = me
        .account_entry(&app, &cut, later, Some(first.epoch))
        .unwrap();
    let (status, answer) = http(addr, "POST", ENTRIES, &sent).await;
    assert_eq!(status, 200);
    let renewed = check_confirmed_account(&sent, &answer, &app).unwrap();
    assert_eq!(renewed.code, first.code);
    let last = renewed.level_until.unwrap() - 1;
    assert!(last > first.level_until.unwrap());
    assert_eq!(list.level(&account, last).await.unwrap(), Some(2));
}

/// Un nodo completo, testigo único, con la hora `time`.
async fn start(list: &Arc<Registry>, time: &Arc<AtomicI64>) -> Arc<Node> {
    let config = NodeConfig {
        door: door(),
        key: key(WITNESS),
        listen: vec![],
        max_incoming: 0,
        known: vec![],
        tick: Duration::from_millis(200),
    };
    let time = Arc::clone(time);
    let clock = Arc::new(move || time.load(Ordering::Relaxed));
    let node = Node::start(Arc::clone(list), config, clock).await;
    Arc::new(node.unwrap())
}

/// El recorrido de un invitado: recoge su invitación, se inscribe con ella, espera a que
/// lleguen otros y entonces crea la cuenta (ADR-047).
#[sqlx::test]
async fn a_guest_enrolls_and_waits_for_company(pool: PgPool) {
    let list = Arc::new(node_with(&pool, &[WITNESS], Arc::new(Membership), WITNESS));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let time = Arc::new(AtomicI64::new(T0));
    let (_current, node) = watch::channel(Some(start(&list, &time).await));
    let clock = Arc::clone(&time);
    let clock = Arc::new(move || clock.load(Ordering::Relaxed));
    tokio::spawn(serve_entrance(listener, Arc::clone(&list), node, clock));
    let app = MemoryListContext {
        invite_root_key: pk(ROOT),
        witness_sets: [(1, vec![pk(WITNESS)])].into(),
        ..Default::default()
    };
    let enroll = async |now: i64| {
        let offer = offer_from_root(&key(ROOT), now, None).unwrap();
        let path = format!("/v1/invites/{}", encode_key(&offer.code.box_id().unwrap()));
        assert_eq!(http(addr, "PUT", &path, &offer.parcel).await.0, 204);
        let (_, parcel) = http(addr, "GET", &path, b"").await;
        let invite = Invite::open(&offer.code, &parcel).unwrap();
        let who = AccountSecret::generate().unwrap();
        let sent = who.enroll_entry(&app, &offer.code, &invite, now).unwrap();
        let (status, answer) = http(addr, "POST", ENTRIES, &sent).await;
        assert_eq!(status, 200);
        check_confirmed_enrollment(&sent, &answer, &app).unwrap();
        // Lo que no está confirmado no vale.
        assert!(check_confirmed_enrollment(&sent, &sent, &app).is_err());
        who
    };
    for _ in 0..19 {
        enroll(T0).await;
    }
    let enrolled = next_mark(T0) + 60;
    time.store(enrolled, Ordering::Relaxed);
    let before = cut_of(addr, enrolled, &app).await;
    let guest = enroll(enrolled).await;
    let wait =
        |cut: &[u8], now| account_wait(&app, Some(&before[..]), Some(cut), enrolled, now).unwrap();
    let until = wait(&before, enrolled).unwrap();

    // En el corte siguiente está sola: su cuenta la delataría.
    let mut now = next_mark(enrolled) + 60;
    time.store(now, Ordering::Relaxed);
    assert_eq!(wait(&cut_of(addr, now, &app).await, now), Some(until));
    for _ in 0..4 {
        enroll(now).await;
    }
    now = next_mark(now) + 60;
    time.store(now, Ordering::Relaxed);
    let cut = cut_of(addr, now, &app).await;
    assert_eq!(wait(&cut, now), None);
    let sent = guest.account_entry(&app, &cut, now, None).unwrap();
    assert_eq!(http(addr, "POST", ENTRIES, &sent).await.0, 200);

    // Si no hubiera llegado nadie más, a esa hora aún da tiempo a servir en 24 horas.
    assert_eq!(wait(&before, until), None);
    let alone = guest.account_entry(&app, &cut, until, None).unwrap();
    let entry = check_entry(&alone, &app).unwrap();
    let Body::Account(account) = entry.body() else {
        panic!("no es una cuenta");
    };
    assert!(account.valid_from <= enrolled + 86_400);
}

/// Espera al corte de la última hora fija.
async fn cut_of(addr: SocketAddr, now: i64, app: &MemoryListContext) -> Vec<u8> {
    let limit = Instant::now() + Duration::from_secs(40);
    loop {
        let (status, raw) = http(addr, "GET", CUT, b"").await;
        if status == 200
            && let Body::Cut(cut) = check_entry(&raw, app).unwrap().body()
            && cut.as_of == last_mark(now)
        {
            check_offered_cut(&raw, Group::Level2, app, now, Some(cut.number)).unwrap();
            let next = Some(cut.number + 1);
            assert!(check_offered_cut(&raw, Group::Level2, app, now, next).is_err());
            return raw;
        }
        assert!(Instant::now() < limit, "no hay corte");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[sqlx::test]
async fn what_is_not_an_entry_is_refused(pool: PgPool) {
    let list = Arc::new(node(&pool, WITNESS));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (_current, node) = watch::channel(None);
    tokio::spawn(serve_entrance(listener, Arc::clone(&list), node, fixed(T0)));

    let huge = vec![b'0'; MAX_NEW_ENTRY + 1];
    for (method, path, body, expected) in [
        ("POST", ENTRIES, &huge[..], (413, "E_ENTRY_TOO_LARGE")),
        ("GET", ENTRIES, b"", (405, "E_METHOD_NOT_ALLOWED")),
        ("GET", "/v1/list/cuts/level9", b"", (404, "E_NOT_FOUND")),
        ("GET", "/", b"", (404, "E_NOT_FOUND")),
    ] {
        let answer = http(addr, method, path, body).await;
        assert_eq!(code(&answer), (expected.0, expected.1.to_owned()));
    }

    // No se abre a la red.
    let open = TcpListener::bind("0.0.0.0:0").await.unwrap();
    let (_other, node) = watch::channel(None);
    assert!(serve_entrance(open, list, node, fixed(T0)).await.is_err());
}
