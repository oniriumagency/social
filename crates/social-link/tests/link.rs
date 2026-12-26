//! El canal entre el administrador y el portero (ADR-031).
#![allow(clippy::unwrap_used, clippy::panic)]

use std::net::SocketAddr;

use proptest::collection::vec;
use proptest::prelude::*;
use social_link::{
    Command, Event, LinkError, MAX_BODY_BYTES, MAX_FRAME_BYTES, MAX_LISTEN, Message, frame_len,
    read, to_frame, write,
};

fn addr() -> impl Strategy<Value = SocketAddr> {
    any::<(std::net::IpAddr, u16)>().prop_map(SocketAddr::from)
}

fn body() -> impl Strategy<Value = Vec<u8>> {
    vec(any::<u8>(), 0..200)
}

fn command() -> impl Strategy<Value = Command> {
    prop_oneof![
        (vec(addr(), 0..=MAX_LISTEN), any::<u16>()).prop_map(|(listen, max_connections)| {
            Command::Start {
                listen,
                max_connections,
            }
        }),
        addr().prop_map(|addr| Command::Dial { addr }),
        (any::<u64>(), any::<[u8; 32]>(), body()).prop_map(|(id, peer, body)| Command::Request {
            id,
            peer,
            body
        }),
        (any::<u64>(), body()).prop_map(|(id, body)| Command::Respond { id, body }),
        any::<u64>().prop_map(|id| Command::Refuse { id }),
        any::<[u8; 32]>().prop_map(|peer| Command::Disconnect { peer }),
    ]
}

fn event() -> impl Strategy<Value = Event> {
    prop_oneof![
        any::<[u8; 32]>().prop_map(|key| Event::Ready { key }),
        addr().prop_map(|addr| Event::Listening { addr }),
        addr().prop_map(|addr| Event::ListenFailed { addr }),
        addr().prop_map(|addr| Event::DialFailed { addr }),
        (any::<[u8; 32]>(), proptest::option::of(addr()))
            .prop_map(|(peer, dialed)| Event::Connected { peer, dialed }),
        any::<[u8; 32]>().prop_map(|peer| Event::Disconnected { peer }),
        (any::<u64>(), any::<[u8; 32]>(), body()).prop_map(|(id, peer, body)| Event::Incoming {
            id,
            peer,
            body
        }),
        (any::<u64>(), body()).prop_map(|(id, body)| Event::Response { id, body }),
        any::<u64>().prop_map(|id| Event::Failed { id }),
    ]
}

proptest! {
    #[test]
    fn commands_survive_the_trip(sent in vec(command(), 0..5)) {
        let mut wire = Vec::new();
        for c in &sent {
            write(&mut wire, c).unwrap();
        }
        let mut input = wire.as_slice();
        for c in sent {
            prop_assert_eq!(read::<Command>(&mut input).unwrap(), Some(c));
        }
        prop_assert!(read::<Command>(&mut input).unwrap().is_none());
    }

    #[test]
    fn events_survive_the_trip(sent in event()) {
        let wire = to_frame(&sent).unwrap();
        prop_assert_eq!(read::<Event>(&mut wire.as_slice()).unwrap(), Some(sent));
    }

    /// Lo que se acepta tiene una sola forma en bytes, y nada entra en pánico.
    #[test]
    fn whatever_decodes_encodes_the_same(bytes in vec(any::<u8>(), 0..80), kind in 0u8..11) {
        let mut frame = vec![kind];
        frame.extend(bytes);
        if let Ok(c) = Command::decode(&frame) {
            prop_assert_eq!(c.encode(), frame.clone());
        }
        if let Ok(e) = Event::decode(&frame) {
            prop_assert_eq!(e.encode(), frame);
        }
    }

    #[test]
    fn a_cut_frame_is_an_error(sent in event(), cut in any::<prop::sample::Index>()) {
        let wire = to_frame(&sent).unwrap();
        let cut = 1 + cut.index(wire.len() - 1);
        prop_assert!(matches!(read::<Event>(&mut &wire[..cut]), Err(LinkError::Io(_))));
    }
}

/// Un cambio en el orden de los campos rompería la conversación entre dos versiones.
#[test]
fn the_format_is_fixed() {
    let addr = "192.0.2.1:4001".parse().unwrap();
    let start = Command::Start {
        listen: vec![addr],
        max_connections: 32,
    };
    assert_eq!(
        to_frame(&start).unwrap(),
        [0, 0, 0, 10, 1, 0, 32, 4, 192, 0, 2, 1, 0x0f, 0xa1]
    );
    assert_eq!(
        to_frame(&Event::Response {
            id: 7,
            body: b"ok".to_vec()
        })
        .unwrap(),
        [0, 0, 0, 11, 8, 0, 0, 0, 0, 0, 0, 0, 7, b'o', b'k']
    );
}

#[test]
fn sizes_are_limited_before_reserving_memory() {
    assert!(frame_len([0; 4]).is_err());
    assert!(frame_len([0xff; 4]).is_err());
    let max = u32::try_from(MAX_FRAME_BYTES).unwrap();
    assert!(frame_len(max.to_be_bytes()).is_ok());
    assert!(frame_len((max + 1).to_be_bytes()).is_err());

    let full = Command::Request {
        id: 1,
        peer: [2; 32],
        body: vec![0; MAX_BODY_BYTES],
    };
    assert_eq!(Command::decode(&full.encode()).unwrap(), full);
    let over = Command::Respond {
        id: 1,
        body: vec![0; MAX_BODY_BYTES + 1],
    };
    assert!(Command::decode(&over.encode()).is_err());
}

#[test]
fn extra_bytes_and_unknown_types_are_rejected() {
    for frame in [
        &[][..],
        &[0],
        &[7],
        &[5, 0, 0, 0, 0, 0, 0, 0, 1, 9],
        &[2, 5, 1, 2, 3, 4, 0, 1],
    ] {
        assert!(
            matches!(Command::decode(frame), Err(LinkError::Malformed(_))),
            "{frame:?}"
        );
    }
    let many = Command::Start {
        listen: vec![([0, 0, 0, 0], 1).into(); 9],
        max_connections: 1,
    };
    assert!(Command::decode(&many.encode()).is_err());
}
