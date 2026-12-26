//! Tope de conexiones entrantes por dirección de origen. La llave de transporte es gratis:
//! contar solo por llave dejaría que un equipo ocupara todas las plazas cambiando de llave.
//!
//! Las direcciones solo viven aquí, en memoria, mientras dura la conexión (I-4).

use std::collections::HashMap;
use std::convert::Infallible;
use std::fmt;
use std::net::IpAddr;
use std::task::{Context, Poll};

use libp2p::core::Endpoint;
use libp2p::core::transport::PortUse;
use libp2p::multiaddr::{Multiaddr, Protocol};
use libp2p::swarm::{
    ConnectionDenied, ConnectionId, FromSwarm, NetworkBehaviour, THandlerInEvent, ToSwarm, dummy,
};
use libp2p::{PeerId, swarm};

/// Conexiones entrantes a la vez desde un mismo origen, abiertas o a medio abrir. Varias,
/// porque en una casa puede haber más de un nodo.
pub const MAX_PER_ORIGIN: usize = 4;

#[derive(Debug)]
struct TooMany;

impl fmt::Display for TooMany {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("demasiadas conexiones del mismo origen")
    }
}

impl std::error::Error for TooMany {}

#[derive(Default)]
pub struct Behaviour {
    open: HashMap<ConnectionId, IpAddr>,
}

/// De dónde viene una conexión. En IPv6 cuenta la red /64, porque quien la tiene dispone de
/// todas sus direcciones.
fn origin(addr: &Multiaddr) -> Option<IpAddr> {
    let ip = match addr.iter().next()? {
        Protocol::Ip4(ip) => ip.into(),
        Protocol::Ip6(ip) => IpAddr::from(ip).to_canonical(),
        _ => return None,
    };
    Some(match ip {
        IpAddr::V4(_) => ip,
        IpAddr::V6(ip) => IpAddr::V6((ip.to_bits() >> 64 << 64).into()),
    })
}

impl NetworkBehaviour for Behaviour {
    type ConnectionHandler = dummy::ConnectionHandler;
    type ToSwarm = Infallible;

    fn handle_pending_inbound_connection(
        &mut self,
        connection: ConnectionId,
        _: &Multiaddr,
        remote: &Multiaddr,
    ) -> Result<(), ConnectionDenied> {
        let origin = origin(remote).ok_or_else(|| ConnectionDenied::new(TooMany))?;
        if self.open.values().filter(|o| **o == origin).count() >= MAX_PER_ORIGIN {
            return Err(ConnectionDenied::new(TooMany));
        }
        self.open.insert(connection, origin);
        Ok(())
    }

    fn handle_established_inbound_connection(
        &mut self,
        _: ConnectionId,
        _: PeerId,
        _: &Multiaddr,
        _: &Multiaddr,
    ) -> Result<Self::ConnectionHandler, ConnectionDenied> {
        Ok(dummy::ConnectionHandler)
    }

    fn handle_established_outbound_connection(
        &mut self,
        _: ConnectionId,
        _: PeerId,
        _: &Multiaddr,
        _: Endpoint,
        _: PortUse,
    ) -> Result<Self::ConnectionHandler, ConnectionDenied> {
        Ok(dummy::ConnectionHandler)
    }

    fn on_swarm_event(&mut self, event: FromSwarm<'_>) {
        match event {
            FromSwarm::ConnectionClosed(e) => {
                self.open.remove(&e.connection_id);
            }
            FromSwarm::ListenFailure(e) => {
                self.open.remove(&e.connection_id);
            }
            _ => {}
        }
    }

    fn on_connection_handler_event(
        &mut self,
        _: PeerId,
        _: ConnectionId,
        event: swarm::THandlerOutEvent<Self>,
    ) {
        match event {}
    }

    fn poll(&mut self, _: &mut Context<'_>) -> Poll<ToSwarm<Self::ToSwarm, THandlerInEvent<Self>>> {
        Poll::Pending
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn of(addr: &str) -> Option<IpAddr> {
        origin(&addr.parse().unwrap())
    }

    #[test]
    fn origins_are_grouped() {
        assert_eq!(
            of("/ip4/192.0.2.1/tcp/1"),
            of("/ip4/192.0.2.1/udp/2/quic-v1")
        );
        assert_ne!(of("/ip4/192.0.2.1/tcp/1"), of("/ip4/192.0.2.2/tcp/1"));
        assert_eq!(
            of("/ip6/2001:db8::1/tcp/1"),
            of("/ip6/2001:db8::ffff:0:0:9/tcp/1")
        );
        assert_ne!(
            of("/ip6/2001:db8::1/tcp/1"),
            of("/ip6/2001:db8:0:1::1/tcp/1")
        );
        assert_eq!(
            of("/ip6/::ffff:192.0.2.1/tcp/1"),
            of("/ip4/192.0.2.1/tcp/1")
        );
        assert_eq!(of("/memory/1"), None);
    }

    #[test]
    fn a_full_origin_does_not_block_others() {
        let mut b = Behaviour::default();
        let local: Multiaddr = "/ip4/192.0.2.9/tcp/1".parse().unwrap();
        let mut call = |remote: &str| {
            b.handle_pending_inbound_connection(
                ConnectionId::new_unchecked(b.open.len()),
                &local,
                &remote.parse().unwrap(),
            )
            .is_ok()
        };
        for _ in 0..MAX_PER_ORIGIN {
            assert!(call("/ip4/192.0.2.1/tcp/1"));
        }
        assert!(!call("/ip4/192.0.2.1/tcp/1"));
        assert!(call("/ip4/192.0.2.2/tcp/1"));
    }
}
