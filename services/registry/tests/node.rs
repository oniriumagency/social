//! Nodos completos: cada uno con su lista en PostgreSQL y su portero de verdad, conectados
//! en la misma máquina.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::net::{SocketAddr, TcpListener, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::{Command as Process, Stdio};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use common::*;
use social_core::list::MARK;
use social_link::{Command, Event};
use social_registry::Registry;
use social_registry::node::{Clock, KnownNode, Node, NodeConfig, Status};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};

const WAIT: Duration = Duration::from_secs(40);

/// Compila el portero, que vive en otro workspace, y devuelve el programa.
fn door() -> PathBuf {
    static DOOR: OnceLock<PathBuf> = OnceLock::new();
    DOOR.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let target = root.join("target/net");
        let built = Process::new(env!("CARGO"))
            .args(["build", "--locked", "--manifest-path"])
            .arg(root.join("crates/social-net/Cargo.toml"))
            .arg("--target-dir")
            .arg(&target)
            .status()
            .unwrap();
        assert!(built.success(), "el portero no compila");
        let name = format!("social-net{}", std::env::consts::EXE_SUFFIX);
        target.join("debug").join(name)
    })
    .clone()
}

/// Dirección local con el mismo puerto libre en TCP y en UDP.
fn free_addr() -> SocketAddr {
    loop {
        let tcp = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = tcp.local_addr().unwrap();
        if UdpSocket::bind(addr).is_ok() {
            return addr;
        }
    }
}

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
    until("conexión", async || node.status().nodes == nodes).await;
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
    connected(&m, 1).await;
    let raw = invite(100, "a", T0);
    let early = m.publish(&raw).await.unwrap_err();
    assert_eq!(early.code(), "E_WITNESSES_UNAVAILABLE");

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
            nodes: 1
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
        witnesses.push((net.start(&list, me, addr, &[]).await, list));
        known.push((me, addr));
    }
    let node = net.start(&here, 70, free_addr(), &known).await;
    connected(&node, 3).await;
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
