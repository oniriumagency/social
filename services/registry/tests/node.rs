//! Nodos completos: cada uno con su lista en PostgreSQL y su portero de verdad, conectados
//! en la misma máquina.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::{Command as Process, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

use common::*;
use social_core::kinds::DAY;
use social_core::list::{MARK, last_mark};
use social_link::{Command, Event};
use social_registry::Registry;
use social_registry::node::{Clock, KnownNode, Node, NodeConfig, Status};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};

const WAIT: Duration = Duration::from_secs(40);

struct Net {
    options: PgConnectOptions,
    set: Vec<u32>,
    time: Arc<AtomicI64>,
}

impl Net {
    fn new(options: PgConnectOptions, set: &[u32]) -> Self {
        Self {
            options,
            set: set.to_vec(),
            time: Arc::new(AtomicI64::new(T0)),
        }
    }

    async fn list(&self, schema: &'static str, me: u32) -> Arc<Registry> {
        Arc::new(peer_with(&self.options, schema, &self.set, me).await)
    }

    async fn start(
        &self,
        list: &Arc<Registry>,
        me: u32,
        addr: SocketAddr,
        known: &[(u32, SocketAddr)],
    ) -> Node {
        let time = Arc::clone(&self.time);
        let clock: Clock = Arc::new(move || time.load(Ordering::Relaxed));
        let config = NodeConfig {
            door: door(),
            key: key(me),
            listen: vec![addr],
            max_incoming: 8,
            known: known
                .iter()
                .map(|(n, addr)| KnownNode {
                    key: pk(*n),
                    addr: *addr,
                })
                .collect(),
            tick: Duration::from_millis(300),
        };
        Node::start(Arc::clone(list), config, clock).await.unwrap()
    }
}

async fn until(what: &str, mut ready: impl AsyncFnMut() -> bool) {
    let limit = Instant::now() + WAIT;
    while !ready().await {
        assert!(Instant::now() < limit, "no ocurrió: {what}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn connected(node: &Node, nodes: usize) {
    until("conexión", async || {
        node.status().nodes == nodes && node.status().synced
    })
    .await;
}

async fn has(list: &Registry, ids: &[[u8; 32]]) {
    until("entrada recibida", async || {
        let have = list.ids().await.unwrap();
        ids.iter().all(|id| have.contains(id))
    })
    .await;
}

#[sqlx::test]
async fn an_entry_reaches_the_witness_and_every_node(_: PgPoolOptions, options: PgConnectOptions) {
    let net = Net::new(options, &[WITNESS]);
    let (witness, middle, far) = (
        net.list("a", WITNESS).await,
        net.list("b", 60).await,
        net.list("c", 61).await,
    );
    let (at_w, at_m) = (free_addr(), free_addr());
    // El último solo conoce al del medio, y el del medio arranca antes que el testigo.
    let m = net.start(&middle, 60, at_m, &[(WITNESS, at_w)]).await;
    let _f = net.start(&far, 61, free_addr(), &[(60, at_m)]).await;
    until("conexión", async || m.status().nodes == 1).await;
    let raw = invite(100, "a", T0);
    // El otro no sirve para saber si le falta algo.
    let early = m.publish(&raw).await.unwrap_err();
    assert_eq!(early.code(), "E_NODE_BEHIND");

    let w = net.start(&witness, WITNESS, at_w, &[]).await;
    connected(&m, 2).await;
    let confirmed = m.publish(&raw).await.unwrap();
    let id = id_of(&raw);
    for list in [&witness, &middle, &far] {
        has(list, &[id]).await;
        assert_eq!(list.entry(&id).await.unwrap().unwrap(), confirmed);
    }
    let rejected = m.publish(&invite(100, "b", T0)).await.unwrap_err();
    assert_eq!(rejected.code(), "E_CODE_USED");

    // Al llegar la hora fija, el testigo hace los cortes y también se reparten.
    net.time.store(T0 + MARK + 60, Ordering::Relaxed);
    until("cortes", async || witness.ids().await.unwrap().len() == 4).await;
    let all = witness.ids().await.unwrap();
    has(&middle, &all).await;
    has(&far, &all).await;
    assert_eq!(
        w.status(),
        Status {
            door: true,
            listening: true,
            nodes: 1,
            synced: true,
        }
    );
}

#[sqlx::test]
async fn one_of_four_witnesses_may_be_missing(_: PgPoolOptions, options: PgConnectOptions) {
    let net = Net::new(options, &[WITNESS, 60, 61, 62]);
    let here = net.list("z", 70).await;
    let mut witnesses = Vec::new();
    let mut known = Vec::new();
    for (schema, me) in [("a", WITNESS), ("b", 60), ("c", 61)] {
        let (list, addr) = (net.list(schema, me).await, free_addr());
        witnesses.push((net.start(&list, me, addr, &known).await, list));
        known.push((me, addr));
    }
    let node = net.start(&here, 70, free_addr(), &known).await;
    connected(&node, 3).await;
    for (witness, _) in &witnesses {
        connected(witness, 3).await;
    }
    let raw = invite(100, "a", T0);
    node.publish(&raw).await.unwrap();
    for (_, list) in &witnesses {
        has(list, &[id_of(&raw)]).await;
    }

    witnesses.pop();
    connected(&node, 2).await;
    let late = node.publish(&invite(101, "b", T0)).await.unwrap_err();
    assert_eq!(late.code(), "E_WITNESSES_UNAVAILABLE");
}

#[sqlx::test]
async fn a_node_with_another_key_is_not_trusted(_: PgPoolOptions, options: PgConnectOptions) {
    let net = Net::new(options, &[WITNESS]);
    let (thief, victim) = (net.list("a", THIEF).await, net.list("b", 60).await);
    let addr = free_addr();
    let _t = net.start(&thief, THIEF, addr, &[]).await;
    let v = net
        .start(&victim, 60, free_addr(), &[(WITNESS, addr)])
        .await;
    let limit = Instant::now() + Duration::from_secs(3);
    while Instant::now() < limit {
        assert_eq!(v.status().nodes, 0);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Un portero ajeno que no se presenta no consigue firmas ni guarda nada.
#[sqlx::test]
async fn nobody_is_served_before_saying_who_they_are(_: PgPoolOptions, options: PgConnectOptions) {
    let net = Net::new(options, &[WITNESS]);
    let list = net.list("a", WITNESS).await;
    let addr = free_addr();
    let _w = net.start(&list, WITNESS, addr, &[]).await;
    let raw = invite(100, "a", T0);
    tokio::task::spawn_blocking(move || {
        let mut child = Process::new(door())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        let mut output = child.stdout.take().unwrap();
        let mut next = || social_link::read::<Event>(&mut output).unwrap().unwrap();
        assert!(matches!(next(), Event::Ready { .. }));
        let start = Command::Start {
            listen: Vec::new(),
            max_incoming: 1,
        };
        social_link::write(&mut input, &start).unwrap();
        // 2 pide una firma; 9 no es ningún mensaje.
        for body in [[&[2], &raw[..]].concat(), vec![9]] {
            social_link::write(&mut input, &Command::Dial { addr }).unwrap();
            let peer = loop {
                match next() {
                    Event::Connected { peer, .. } => break peer,
                    // El testigo puede no escuchar todavía.
                    Event::DialFailed { .. } => {
                        social_link::write(&mut input, &Command::Dial { addr }).unwrap();
                    }
                    other => panic!("{other:?}"),
                }
            };
            let ask = Command::Request { id: 1, peer, body };
            social_link::write(&mut input, &ask).unwrap();
            let seen = [next(), next()];
            assert!(seen.contains(&Event::Failed { id: 1 }), "{seen:?}");
            assert!(seen.contains(&Event::Disconnected { peer }), "{seen:?}");
        }
        drop(input);
        child.wait().unwrap();
    })
    .await
    .unwrap();
    assert!(list.ids().await.unwrap().is_empty());
}

#[sqlx::test]
async fn a_missing_door_is_reported(_: PgPoolOptions, options: PgConnectOptions) {
    let net = Net::new(options, &[WITNESS]);
    let list = net.list("a", WITNESS).await;
    let config = NodeConfig {
        door: PathBuf::from("no-existe"),
        key: key(WITNESS),
        listen: Vec::new(),
        max_incoming: 1,
        known: Vec::new(),
        tick: Duration::from_secs(1),
    };
    let error = Node::start(list, config, Arc::new(|| T0))
        .await
        .err()
        .unwrap();
    assert_eq!(error.code(), "E_LINK_IO");
}

/// La interfaz tiene que poder decir cuál de las dos mitades falla.
#[sqlx::test]
async fn the_status_tells_when_the_door_dies(_: PgPoolOptions, options: PgConnectOptions) {
    // Con nombre propio, para cerrar este portero y no el de otra prueba.
    let name = format!("door{}{}", std::process::id(), std::env::consts::EXE_SUFFIX);
    let program = door().with_file_name(&name);
    std::fs::hard_link(door(), &program).unwrap();
    let net = Net::new(options, &[WITNESS]);
    let list = net.list("a", WITNESS).await;
    let config = NodeConfig {
        door: program.clone(),
        key: key(WITNESS),
        listen: vec![free_addr()],
        max_incoming: 1,
        known: Vec::new(),
        tick: Duration::from_millis(300),
    };
    let node = Node::start(Arc::clone(&list), config, Arc::new(|| T0))
        .await
        .unwrap();
    until("portero abierto", async || node.status().listening).await;

    let (kill, args) = if cfg!(windows) {
        ("taskkill", ["/F", "/IM"])
    } else {
        ("pkill", ["-9", "-x"])
    };
    let killed = Process::new(kill).args(args).arg(&name).status().unwrap();
    assert!(killed.success());
    let down = Status {
        door: false,
        listening: false,
        nodes: 0,
        synced: true,
    };
    until("portero cerrado", async || node.status() == down).await;
    // La lista sigue sirviendo.
    node.publish(&invite(100, "a", T0)).await.unwrap();
    assert_eq!(list.ids().await.unwrap().len(), 1);
    drop(node);
    std::fs::remove_file(program).unwrap();
}

/// El portero admite pocas peticiones a la vez: las demás esperan turno, no fallan.
#[sqlx::test]
async fn many_entries_at_once_wait_their_turn(_: PgPoolOptions, options: PgConnectOptions) {
    let net = Net::new(options, &[WITNESS]);
    let (witness, other) = (net.list("a", WITNESS).await, net.list("b", 60).await);
    let addr = free_addr();
    let w = Arc::new(net.start(&witness, WITNESS, addr, &[]).await);
    let n = Arc::new(net.start(&other, 60, free_addr(), &[(WITNESS, addr)]).await);
    connected(&n, 1).await;
    connected(&w, 1).await;
    // En los dos sentidos: uno pide firmas mientras el otro reparte.
    let mut tasks = tokio::task::JoinSet::new();
    let mut ids = Vec::new();
    for i in 0..24 {
        let raw = invite(100 + i, &format!("c{i}"), T0);
        ids.push(id_of(&raw));
        let node = Arc::clone(if i % 3 == 0 { &w } else { &n });
        tasks.spawn(async move { node.publish(&raw).await.map(|_| ()) });
    }
    while let Some(done) = tasks.join_next().await {
        done.unwrap().unwrap();
    }
    has(&witness, &ids).await;
    has(&other, &ids).await;
}

/// Llena una lista: inscripciones, cortes, un alta, un cambio de llave cancelado y otro
/// pedido. Devuelve una hora 90 días posterior.
async fn months(list: &Registry) -> i64 {
    let (_, cuts, now) = populate(list, 20, T0).await;
    accept(list, &account(&alice(cuts[1], now)), now).await;
    let effective_at = last_mark(now) + 13 * MARK;
    let first = rotate(ALICE, ALICE_NEW, now, effective_at);
    accept(list, &first, now).await;
    accept(list, &cancel(ALICE, &id_of(&first), now), now).await;
    accept(list, &rotate(ALICE, BOB, now, effective_at), now).await;
    now + 90 * DAY
}

#[sqlx::test]
async fn a_node_that_was_off_for_months_catches_up(_: PgPoolOptions, options: PgConnectOptions) {
    let net = Net::new(options, &[WITNESS]);
    let (witness, away, old) = (
        net.list("a", WITNESS).await,
        net.list("b", 60).await,
        net.list("c", 61).await,
    );
    // Lo último que supo uno de ellos antes de apagarse.
    let known = accept(&witness, &invite(99, "primera", T0), T0).await;
    away.import(&known, T0).await.unwrap();
    let now = months(&witness).await;
    // Mientras tanto cambiaron los testigos, y siguieron entrando personas.
    let set = witness.propose_witness_set(&[pk(NEW_WITNESS)], now).await;
    confirmed(set.unwrap());
    let next = Arc::new(peer_with(&net.options, "d", &[WITNESS], NEW_WITNESS).await);
    net.time.store(now, Ordering::Relaxed);
    let (at_w, at_n) = (free_addr(), free_addr());
    let _w = net.start(&witness, WITNESS, at_w, &[]).await;
    // El testigo nuevo empieza de cero.
    let n = net
        .start(&next, NEW_WITNESS, at_n, &[(WITNESS, at_w)])
        .await;
    connected(&n, 1).await;
    n.publish(&invite(400, "tarde", now)).await.unwrap();

    let a = net
        .start(&away, 60, free_addr(), &[(NEW_WITNESS, at_n)])
        .await;
    let o = net
        .start(&old, 61, free_addr(), &[(NEW_WITNESS, at_n)])
        .await;
    connected(&a, 1).await;
    connected(&o, 1).await;
    let all = next.summary().await.unwrap();
    assert_eq!(all.set, 2);
    assert!(next.ids().await.unwrap().len() >= 27);
    for list in [&away, &old] {
        assert_eq!(list.summary().await.unwrap(), all);
        assert_eq!(list.settle(now).await.unwrap(), 0);
    }
    until("testigo viejo al día", async || {
        witness.summary().await.unwrap() == all
    })
    .await;
    // Y siguen recibiendo lo nuevo.
    let raw = invite(401, "otra", now);
    a.publish(&raw).await.unwrap();
    has(&old, &[id_of(&raw)]).await;
}

/// Un nodo apagado con el conjunto del ladrón vuelve al del dueño, y recupera lo que solo
/// tenía el dueño.
#[sqlx::test]
async fn catching_up_undoes_a_stolen_witness(_: PgPoolOptions, options: PgConnectOptions) {
    let net = Net::new(options, &[WITNESS]);
    let stolen = net.list("a", WITNESS).await;
    let (owner, victim) = (net.list("b", 60).await, net.list("c", 61).await);
    let shared = accept(&stolen, &invite(100, "a", T0), T0).await;
    let late = accept(&stolen, &invite(102, "b", T0), T0).await;
    owner.import(&shared, T0).await.unwrap();
    owner.import(&late, T0).await.unwrap();
    let ids = owner.ids().await.unwrap();
    let owner_set = emergency(2, NEW_WITNESS, &ids);
    assert!(owner.apply_witness_set(&owner_set, &ids, T0).await.unwrap());

    // La víctima no conoce `late`, y aplicó el conjunto del ladrón.
    victim.import(&shared, T0).await.unwrap();
    let known = victim.ids().await.unwrap();
    let thief = peer_with(&net.options, "d", &[WITNESS], WITNESS).await;
    thief.import(&shared, T0).await.unwrap();
    let thief_set = thief.propose_witness_set(&[pk(THIEF)], T0).await;
    let thief_set = confirmed(thief_set.unwrap());
    assert!(
        victim
            .apply_witness_set(&thief_set, &known, T0)
            .await
            .unwrap()
    );

    let addr = free_addr();
    let _o = net.start(&owner, 60, addr, &[]).await;
    let v = net.start(&victim, 61, free_addr(), &[(60, addr)]).await;
    connected(&v, 1).await;
    assert_eq!(
        victim.summary().await.unwrap(),
        owner.summary().await.unwrap()
    );
    assert_eq!(victim.witness_sets().await.unwrap(), vec![owner_set]);
}

/// Robaron el testigo y nombraron a otro. Un nodo que solo conoce al ladrón, y está al día con
/// él, recibe el cambio de emergencia de un nodo cualquiera (ADR-039).
#[sqlx::test]
async fn any_node_can_bring_an_emergency_change(_: PgPoolOptions, options: PgConnectOptions) {
    let net = Net::new(options, &[WITNESS]);
    let stolen = net.list("a", WITNESS).await;
    let (owner, victim) = (net.list("b", 60).await, net.list("c", 61).await);
    let thief = net.list("d", THIEF).await;
    let shared = accept(&stolen, &invite(100, "a", T0), T0).await;
    for list in [&owner, &victim, &thief] {
        list.import(&shared, T0).await.unwrap();
    }
    let known = victim.ids().await.unwrap();
    // Solo la tiene el dueño, y el cambio de emergencia la conserva.
    let late = accept(&stolen, &invite(102, "b", T0), T0).await;
    owner.import(&late, T0).await.unwrap();
    let ids = owner.ids().await.unwrap();
    let owner_set = emergency(2, NEW_WITNESS, &ids);
    assert!(owner.apply_witness_set(&owner_set, &ids, T0).await.unwrap());

    let source = peer_with(&net.options, "e", &[WITNESS], WITNESS).await;
    source.import(&shared, T0).await.unwrap();
    let thief_set = source.propose_witness_set(&[pk(THIEF)], T0).await;
    let thief_set = confirmed(thief_set.unwrap());
    for list in [&victim, &thief] {
        assert!(
            list.apply_witness_set(&thief_set, &known, T0)
                .await
                .unwrap()
        );
    }

    let (at_t, at_v) = (free_addr(), free_addr());
    let _t = net.start(&thief, THIEF, at_t, &[]).await;
    let v = net.start(&victim, 61, at_v, &[(THIEF, at_t)]).await;
    connected(&v, 1).await;
    assert_eq!(victim.witness_sets().await.unwrap(), vec![thief_set]);

    // La víctima no tiene configurado al dueño, ni es testigo de su conjunto.
    let _o = net.start(&owner, 60, free_addr(), &[(61, at_v)]).await;
    until("cambio de emergencia", async || {
        victim.witness_sets().await.unwrap() == vec![owner_set.clone()]
    })
    .await;
    assert_eq!(
        victim.summary().await.unwrap(),
        owner.summary().await.unwrap()
    );
}

/// Sin haber comparado su lista con nadie, un nodo no recibe altas (ADR-030, punto 8).
#[sqlx::test]
async fn a_node_that_is_behind_takes_no_entries(_: PgPoolOptions, options: PgConnectOptions) {
    let net = Net::new(options, &[WITNESS]);
    let list = net.list("a", 60).await;
    let node = net.start(&list, 60, free_addr(), &[]).await;
    let error = node.publish(&invite(100, "a", T0)).await.unwrap_err();
    assert_eq!(error.code(), "E_NODE_BEHIND");
}

/// Un nodo cualquiera puede contestar el mismo resumen, pero eso no deja a otro al día: le
/// serviría para que un testigo atrasado firmara con una lista vieja.
#[sqlx::test]
async fn a_stranger_cannot_say_that_nothing_is_missing(
    _: PgPoolOptions,
    options: PgConnectOptions,
) {
    let net = Net::new(options, &[WITNESS, 60]);
    let (late, stranger) = (net.list("a", WITNESS).await, net.list("b", THIEF).await);
    let addr = free_addr();
    let w = net.start(&late, WITNESS, addr, &[]).await;
    let _s = net
        .start(&stranger, THIEF, free_addr(), &[(WITNESS, addr)])
        .await;
    until("conexión", async || w.status().nodes == 1).await;
    // Unas cuantas comparaciones: hay una cada 20 revisiones.
    let limit = Instant::now() + Duration::from_secs(8);
    while Instant::now() < limit {
        assert!(!w.status().synced);
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let refused = w.publish(&invite(100, "a", T0)).await.unwrap_err();
    assert_eq!(refused.code(), "E_NODE_BEHIND");
    assert_eq!(
        late.summary().await.unwrap(),
        stranger.summary().await.unwrap()
    );
}
