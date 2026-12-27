//! Porteros de verdad: cada prueba arranca el programa compilado y le habla como lo hará el
//! administrador, por la entrada y la salida estándar.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, UdpSocket};
use std::process::{Child, ChildStdin, Command as Process, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};

use social_link::{Command, Event, MAX_BODY_BYTES, TransportKey};

const WAIT: Duration = Duration::from_secs(40);

struct Door {
    child: Child,
    input: Option<ChildStdin>,
    events: Receiver<Event>,
    key: TransportKey,
}

impl Door {
    fn spawn() -> Self {
        let mut child = Process::new(env!("CARGO_BIN_EXE_social-net"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take();
        let mut out = child.stdout.take().unwrap();
        let (tx, events) = channel();
        thread::spawn(move || {
            while let Ok(Some(event)) = social_link::read(&mut out) {
                if tx.send(event).is_err() {
                    break;
                }
            }
        });
        let Event::Ready { key } = events.recv_timeout(WAIT).unwrap() else {
            panic!("el primer mensaje no es Ready");
        };
        Self {
            child,
            input,
            events,
            key,
        }
    }

    /// Portero abierto. Devuelve también su dirección, si escucha.
    fn start(listen: bool) -> (Self, SocketAddr) {
        Self::start_with(listen, 8)
    }

    fn start_with(listen: bool, max_incoming: u16) -> (Self, SocketAddr) {
        let mut door = Self::spawn();
        let addr = free_addr();
        let listen = if listen { vec![addr] } else { Vec::new() };
        let expected = listen.clone();
        door.send(&Command::Start {
            listen,
            max_incoming,
        });
        for addr in expected {
            assert_eq!(door.next(), Event::Listening { addr });
        }
        (door, addr)
    }

    fn send(&mut self, command: &Command) {
        social_link::write(self.input.as_mut().unwrap(), command).unwrap();
    }

    fn next(&self) -> Event {
        self.events.recv_timeout(WAIT).unwrap()
    }

    fn quiet(&self, time: Duration) {
        assert_eq!(
            self.events.recv_timeout(time),
            Err(RecvTimeoutError::Timeout)
        );
    }

    fn dial(&mut self, addr: SocketAddr, peer: TransportKey) {
        self.send(&Command::Dial { addr });
        assert_eq!(
            self.next(),
            Event::Connected {
                peer,
                dialed: Some(addr)
            }
        );
    }

    /// Espera a que el programa termine solo.
    fn exit(&mut self) -> (bool, String) {
        let limit = Instant::now() + WAIT;
        let status = loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                break status;
            }
            assert!(Instant::now() < limit, "el portero no se cerró");
            thread::sleep(Duration::from_millis(20));
        };
        let mut stderr = String::new();
        self.child
            .stderr
            .take()
            .unwrap()
            .read_to_string(&mut stderr)
            .unwrap();
        (status.success(), stderr)
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        // Si ya terminó, no hay nada que cerrar.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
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

/// Dos porteros conectados: `a` llamó a `b`.
fn pair() -> (Door, Door, SocketAddr) {
    let (b, addr) = Door::start(true);
    let (mut a, _) = Door::start(false);
    a.dial(addr, b.key);
    assert_eq!(
        b.next(),
        Event::Connected {
            peer: a.key,
            dialed: None
        }
    );
    (a, b, addr)
}

#[test]
fn two_nodes_talk_in_both_directions() {
    let (mut a, mut b, _) = pair();
    let big = vec![7; MAX_BODY_BYTES];
    a.send(&Command::Request {
        id: 1,
        peer: b.key,
        body: big.clone(),
    });
    assert_eq!(
        b.next(),
        Event::Incoming {
            id: 0,
            peer: a.key,
            body: big.clone()
        }
    );
    b.send(&Command::Respond {
        id: 0,
        body: big.clone(),
    });
    assert_eq!(a.next(), Event::Response { id: 1, body: big });

    // El que recibió la llamada también puede preguntar, sin escuchar el otro.
    b.send(&Command::Request {
        id: 1,
        peer: a.key,
        body: Vec::new(),
    });
    assert_eq!(
        a.next(),
        Event::Incoming {
            id: 0,
            peer: b.key,
            body: Vec::new()
        }
    );
    a.send(&Command::Respond {
        id: 0,
        body: b"ok".to_vec(),
    });
    assert_eq!(
        b.next(),
        Event::Response {
            id: 1,
            body: b"ok".to_vec()
        }
    );
}

#[test]
fn refusing_or_leaving_fails_the_request() {
    let (mut a, mut b, _) = pair();
    a.send(&Command::Request {
        id: 1,
        peer: b.key,
        body: b"x".to_vec(),
    });
    assert_eq!(
        b.next(),
        Event::Incoming {
            id: 0,
            peer: a.key,
            body: b"x".to_vec()
        }
    );
    b.send(&Command::Refuse { id: 0 });
    assert_eq!(a.next(), Event::Failed { id: 1 });

    a.send(&Command::Request {
        id: 2,
        peer: b.key,
        body: b"y".to_vec(),
    });
    assert!(matches!(b.next(), Event::Incoming { id: 1, .. }));
    b.send(&Command::Disconnect { peer: a.key });
    let mut seen = [a.next(), a.next()];
    seen.sort_by_key(|e| matches!(e, Event::Failed { .. }));
    assert_eq!(
        seen,
        [Event::Disconnected { peer: b.key }, Event::Failed { id: 2 }]
    );
    assert_eq!(b.next(), Event::Disconnected { peer: a.key });

    // Sin conexión, la petición falla en el acto.
    a.send(&Command::Request {
        id: 3,
        peer: b.key,
        body: Vec::new(),
    });
    assert_eq!(a.next(), Event::Failed { id: 3 });
}

#[test]
fn a_flood_of_requests_does_not_reach_the_administrator() {
    let (mut a, b, _) = pair();
    for id in 0..20 {
        a.send(&Command::Request {
            id,
            peer: b.key,
            body: b"x".to_vec(),
        });
    }
    for _ in 0..4 {
        assert!(matches!(b.next(), Event::Incoming { .. }));
    }
    b.quiet(Duration::from_secs(2));
}

/// Con el puerto UDP ocupado por otro programa, la llamada llega por TCP.
#[test]
fn tcp_is_the_fallback() {
    let addr = free_addr();
    let _busy = UdpSocket::bind(addr).unwrap();
    let mut b = Door::spawn();
    b.send(&Command::Start {
        listen: vec![addr],
        max_incoming: 8,
    });
    let mut seen = [b.next(), b.next()];
    seen.sort_by_key(|e| matches!(e, Event::Listening { .. }));
    assert_eq!(
        seen,
        [Event::ListenFailed { addr }, Event::Listening { addr }]
    );
    let (mut a, _) = Door::start(false);
    a.dial(addr, b.key);
}

#[test]
fn dialing_nobody_fails_and_dialing_again_answers() {
    let (mut a, b, addr) = pair();
    a.dial(addr, b.key);
    let nobody = free_addr();
    a.send(&Command::Dial { addr: nobody });
    assert_eq!(a.next(), Event::DialFailed { addr: nobody });
}

#[test]
fn the_connection_limit_holds() {
    let addr = free_addr();
    let mut b = Door::spawn();
    b.send(&Command::Start {
        listen: vec![addr],
        max_incoming: 1,
    });
    assert_eq!(b.next(), Event::Listening { addr });
    let (mut first, _) = Door::start(false);
    first.dial(addr, b.key);
    assert_eq!(
        b.next(),
        Event::Connected {
            peer: first.key,
            dialed: None
        }
    );

    let (mut second, _) = Door::start(false);
    second.send(&Command::Dial { addr });
    // Quien llama puede creer un instante que entró; `b` nunca lo da por conectado.
    loop {
        match second.next() {
            Event::Connected { .. } => {}
            Event::Disconnected { .. } | Event::DialFailed { .. } => break,
            other => panic!("{other:?}"),
        }
    }
    b.quiet(Duration::from_secs(1));
}

/// Un equipo que cambia de llave en cada conexión no ocupa todas las plazas, y el nodo
/// siempre puede llamar.
#[test]
fn one_machine_cannot_take_every_slot() {
    let addr = free_addr();
    let mut b = Door::spawn();
    b.send(&Command::Start {
        listen: vec![addr],
        max_incoming: 8,
    });
    assert_eq!(b.next(), Event::Listening { addr });
    let mut inside = Vec::new();
    for _ in 0..4 {
        let (mut one, _) = Door::start(false);
        one.dial(addr, b.key);
        assert_eq!(
            b.next(),
            Event::Connected {
                peer: one.key,
                dialed: None
            }
        );
        inside.push(one);
    }
    let (mut extra, _) = Door::start(false);
    extra.send(&Command::Dial { addr });
    assert_eq!(extra.next(), Event::DialFailed { addr });

    // Al irse uno, queda sitio.
    let gone = inside.remove(0).key;
    assert_eq!(b.next(), Event::Disconnected { peer: gone });
    extra.dial(addr, b.key);
    assert_eq!(
        b.next(),
        Event::Connected {
            peer: extra.key,
            dialed: None
        }
    );
}

#[test]
fn a_full_node_can_still_call() {
    let (mut b, addr) = Door::start_with(true, 1);
    let (mut a, _) = Door::start(false);
    a.dial(addr, b.key);
    assert_eq!(
        b.next(),
        Event::Connected {
            peer: a.key,
            dialed: None
        }
    );
    let (c, witness) = Door::start(true);
    b.dial(witness, c.key);
    assert_eq!(
        c.next(),
        Event::Connected {
            peer: b.key,
            dialed: None
        }
    );
}

#[test]
fn nothing_opens_before_start() {
    let mut a = Door::spawn();
    let addr = free_addr();
    a.send(&Command::Dial { addr });
    assert_eq!(a.next(), Event::DialFailed { addr });
    a.send(&Command::Request {
        id: 9,
        peer: [1; 32],
        body: Vec::new(),
    });
    assert_eq!(a.next(), Event::Failed { id: 9 });
}

#[test]
fn it_closes_with_the_administrator() {
    let (mut a, _) = Door::start(true);
    a.input = None;
    assert_eq!(a.exit(), (true, String::new()));
}

#[test]
fn a_broken_channel_closes_it_with_an_error() {
    let (mut a, _) = Door::start(false);
    a.input.as_mut().unwrap().write_all(&[0xff; 8]).unwrap();
    assert_eq!(a.exit(), (false, "portero: E_LINK_MALFORMED\n".to_owned()));

    let (mut a, _) = Door::start(false);
    a.send(&Command::Start {
        listen: Vec::new(),
        max_incoming: 1,
    });
    assert_eq!(
        a.exit(),
        (false, "portero: E_DOOR_STARTED_TWICE\n".to_owned())
    );
}

#[test]
fn the_transport_key_changes_on_every_start() {
    assert_ne!(Door::spawn().key, Door::spawn().key);
}

/// Si la conexión o la presentación tardan, el administrador repite la llamada. No puede
/// gastar otra plaza: con dos por nodo, tres nodos de una misma casa no cabrían.
#[test]
fn calling_again_does_not_open_another_connection() {
    let (server, addr) = Door::start(true);
    let mut nodes: Vec<_> = (0..4).map(|_| Door::start(false).0).collect();
    for node in &mut nodes {
        for _ in 0..3 {
            node.send(&Command::Dial { addr });
        }
        let connected = Event::Connected {
            peer: server.key,
            dialed: Some(addr),
        };
        assert_eq!(node.next(), connected);
        node.dial(addr, server.key);
    }
    for node in &nodes {
        node.quiet(Duration::from_millis(300));
    }
}
