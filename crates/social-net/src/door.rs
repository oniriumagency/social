//! La red del nodo: conecta, transporta bytes y no interpreta ninguno.

use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::time::Duration;
use std::{fmt, io};

use futures::StreamExt;
use libp2p::connection_limits::{self, ConnectionLimits};
use libp2p::multiaddr::{Multiaddr, Protocol};
use libp2p::request_response::{
    self, InboundRequestId, Message, OutboundRequestId, ProtocolSupport, ResponseChannel,
};
use libp2p::swarm::dial_opts::DialOpts;
use libp2p::swarm::{ConnectionId, NetworkBehaviour, SwarmEvent};
use libp2p::{PeerId, Swarm, SwarmBuilder, identity, noise, ping, tcp, yamux};
use social_link::{Command, Event, LinkError, TransportKey};
use tokio::sync::mpsc::{Receiver, Sender};

use crate::codec::{Bytes, PROTOCOL};
use crate::origin;

/// Plazo de una petición, desde que sale hasta que llega entera la respuesta.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// Sin peticiones durante este tiempo, la conexión se cierra.
const IDLE_TIMEOUT: Duration = Duration::from_secs(10 * 60);
/// Conexiones a medio abrir desde fuera, a la vez.
const MAX_PENDING_INCOMING: u32 = 16;
/// Conexiones que pide el administrador, a la vez. Van aparte de las entrantes, para que
/// nadie desde fuera le impida llamar a sus testigos.
const MAX_OUTGOING: u32 = 32;
/// Dos, porque dos nodos pueden llamarse a la vez.
const MAX_PER_PEER: u32 = 2;
/// Peticiones recibidas y sin contestar: en total y por nodo. El total no cuenta las que
/// llegan por conexiones que abrió este nodo. El tope por nodo cuenta también
/// las propias, así que el administrador no debe tener más con el mismo nodo a la vez.
const MAX_WAITING: usize = 64;
const MAX_WAITING_PER_PEER: usize = 4;
/// Flujos de una conexión. libp2p cuenta juntos los dos sentidos: con sitio solo para uno,
/// lo que pide un nodo haría fallar lo que le piden a él.
const MAX_STREAMS: usize = 2 * MAX_WAITING_PER_PEER;

/// Por qué se cerró el portero. No incluye direcciones ni contenido.
#[derive(Debug)]
pub enum DoorError {
    /// El canal con el administrador falló.
    Link(LinkError),
    /// El administrador pidió abrir la red dos veces.
    StartedTwice,
    /// No se pudo preparar la red.
    Setup,
}

impl DoorError {
    /// Código estable del error.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Link(e) => e.code(),
            Self::StartedTwice => "E_DOOR_STARTED_TWICE",
            Self::Setup => "E_DOOR_SETUP",
        }
    }
}

impl fmt::Display for DoorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for DoorError {}

impl From<io::Error> for DoorError {
    fn from(_: io::Error) -> Self {
        Self::Setup
    }
}

#[derive(NetworkBehaviour)]
struct Behaviour {
    limits: connection_limits::Behaviour,
    origin: origin::Behaviour,
    /// Detecta conexiones muertas, que por TCP pueden quedar abiertas mucho tiempo.
    ping: ping::Behaviour,
    messages: request_response::Behaviour<Bytes>,
}

/// Una llamada en curso: primero por QUIC y, si falla, por TCP.
#[derive(Clone, Copy)]
struct Dialing {
    addr: SocketAddr,
    tcp: bool,
}

struct Waiting {
    peer: PeerId,
    /// Llegó por una conexión que abrió el otro nodo.
    from_outside: bool,
    request: InboundRequestId,
    channel: ResponseChannel<Vec<u8>>,
}

struct Door {
    swarm: Swarm<Behaviour>,
    dialing: HashMap<ConnectionId, Dialing>,
    /// Conexiones abiertas que pidió el administrador, con quién y a qué dirección.
    outgoing: HashMap<ConnectionId, (TransportKey, SocketAddr)>,
    asked: HashMap<OutboundRequestId, u64>,
    waiting: HashMap<u64, Waiting>,
    next_id: u64,
    listening: HashSet<SocketAddr>,
}

/// Atiende al administrador hasta que cierra el canal.
pub async fn serve(
    mut commands: Receiver<Result<Command, LinkError>>,
    events: Sender<Event>,
) -> Result<(), DoorError> {
    // La llave vive solo en memoria y cambia en cada arranque.
    let key = identity::Keypair::generate_ed25519();
    let public = transport_key(&key.public().to_peer_id()).ok_or(DoorError::Setup)?;
    if events.send(Event::Ready { key: public }).await.is_err() {
        return Ok(());
    }

    let mut door: Option<Door> = None;
    loop {
        let out = tokio::select! {
            command = commands.recv() => match command {
                None => return Ok(()),
                Some(command) => match (command.map_err(DoorError::Link)?, &mut door) {
                    (Command::Start { listen, max_incoming }, None) => {
                        let mut opened = Door::open(&key, max_incoming)?;
                        let failed = opened.listen(&listen);
                        door = Some(opened);
                        failed
                    }
                    (Command::Start { .. }, Some(_)) => return Err(DoorError::StartedTwice),
                    (command, Some(door)) => door.command(command),
                    (command, None) => closed(command),
                },
            },
            event = next(&mut door) => match &mut door {
                Some(door) => door.event(event),
                None => Vec::new(),
            },
        };
        for event in out {
            if events.send(event).await.is_err() {
                return Ok(());
            }
        }
    }
}

/// El evento de red siguiente. Con la red cerrada no llega ninguno.
async fn next(door: &mut Option<Door>) -> SwarmEvent<BehaviourEvent> {
    match door {
        Some(door) => door.swarm.select_next_some().await,
        None => std::future::pending().await,
    }
}

/// Respuesta a una orden que llega antes de abrir la red.
fn closed(command: Command) -> Vec<Event> {
    match command {
        Command::Dial { addr } => vec![Event::DialFailed { addr }],
        Command::Request { id, .. } => vec![Event::Failed { id }],
        _ => Vec::new(),
    }
}

impl Door {
    fn open(key: &identity::Keypair, max_incoming: u16) -> Result<Self, DoorError> {
        let limits = ConnectionLimits::default()
            .with_max_pending_incoming(Some(MAX_PENDING_INCOMING))
            .with_max_established_incoming(Some(u32::from(max_incoming)))
            .with_max_established_outgoing(Some(MAX_OUTGOING))
            .with_max_established_per_peer(Some(MAX_PER_PEER));
        let messages = request_response::Behaviour::with_codec(
            Bytes,
            [(PROTOCOL, ProtocolSupport::Full)],
            request_response::Config::default()
                .with_request_timeout(REQUEST_TIMEOUT)
                .with_max_concurrent_streams(MAX_STREAMS),
        );
        let swarm = SwarmBuilder::with_existing_identity(key.clone())
            .with_tokio()
            .with_tcp(
                tcp::Config::default(),
                noise::Config::new,
                yamux::Config::default,
            )
            .map_err(|_| DoorError::Setup)?
            .with_quic()
            .with_behaviour(|_| Behaviour {
                limits: connection_limits::Behaviour::new(limits),
                origin: origin::Behaviour::default(),
                ping: ping::Behaviour::default(),
                messages,
            })
            .map_err(|_| DoorError::Setup)?
            .with_swarm_config(|c| c.with_idle_connection_timeout(IDLE_TIMEOUT))
            .build();
        Ok(Self {
            swarm,
            dialing: HashMap::new(),
            outgoing: HashMap::new(),
            asked: HashMap::new(),
            waiting: HashMap::new(),
            next_id: 0,
            listening: HashSet::new(),
        })
    }

    /// Escucha en cada dirección por QUIC y por TCP, con el mismo puerto.
    fn listen(&mut self, addrs: &[SocketAddr]) -> Vec<Event> {
        let mut failed = Vec::new();
        for addr in addrs {
            // Con el puerto 0 cada transporte tomaría uno distinto.
            let ok = addr.port() != 0
                && [false, true].map(|tcp| self.swarm.listen_on(multiaddr(*addr, tcp)).is_ok())
                    == [true, true];
            if !ok {
                failed.push(Event::ListenFailed { addr: *addr });
            }
        }
        failed
    }

    fn command(&mut self, command: Command) -> Vec<Event> {
        match command {
            // `serve` ya trató `Start`.
            Command::Start { .. } => {}
            Command::Dial { addr } => {
                // Repetir una llamada no abre otra conexión: gastaría en el otro nodo una de
                // las pocas plazas por origen.
                if let Some((peer, _)) = self.outgoing.values().find(|(_, a)| *a == addr) {
                    return vec![Event::Connected {
                        peer: *peer,
                        dialed: Some(addr),
                    }];
                }
                // En curso: vale la respuesta de la primera.
                if self.dialing.values().all(|d| d.addr != addr) {
                    return self.dial(Dialing { addr, tcp: false });
                }
            }
            Command::Request { id, peer, body } => {
                let Some(peer) = peer_id(&peer).filter(|p| self.swarm.is_connected(p)) else {
                    return vec![Event::Failed { id }];
                };
                let request = self
                    .swarm
                    .behaviour_mut()
                    .messages
                    .send_request(&peer, body);
                self.asked.insert(request, id);
            }
            Command::Respond { id, body } => {
                if let Some(w) = self.waiting.remove(&id) {
                    // Si falla, el otro nodo ya no espera.
                    let _ = self
                        .swarm
                        .behaviour_mut()
                        .messages
                        .send_response(w.channel, body);
                }
            }
            Command::Refuse { id } => {
                self.waiting.remove(&id);
            }
            Command::Disconnect { peer } => {
                if let Some(peer) = peer_id(&peer) {
                    // Si falla, ya no estaba conectado.
                    let _ = self.swarm.disconnect_peer_id(peer);
                }
            }
        }
        Vec::new()
    }

    fn dial(&mut self, mut dialing: Dialing) -> Vec<Event> {
        loop {
            let target = multiaddr(dialing.addr, dialing.tcp);
            let opts = DialOpts::unknown_peer_id().address(target).build();
            let connection = opts.connection_id();
            if self.swarm.dial(opts).is_ok() {
                self.dialing.insert(connection, dialing);
                return Vec::new();
            }
            if dialing.tcp {
                return vec![Event::DialFailed { addr: dialing.addr }];
            }
            dialing.tcp = true;
        }
    }

    fn event(&mut self, event: SwarmEvent<BehaviourEvent>) -> Vec<Event> {
        match event {
            SwarmEvent::Behaviour(BehaviourEvent::Messages(event)) => return self.message(event),
            SwarmEvent::Behaviour(BehaviourEvent::Ping(ping::Event {
                connection,
                result: Err(ping::Failure::Timeout),
                ..
            })) => {
                self.swarm.close_connection(connection);
            }
            SwarmEvent::ConnectionEstablished {
                peer_id,
                connection_id,
                num_established,
                ..
            } => {
                let dialed = self.dialing.remove(&connection_id).map(|d| d.addr);
                let Some(peer) = transport_key(&peer_id) else {
                    // Solo hablamos con llaves Ed25519.
                    self.swarm.close_connection(connection_id);
                    return dialed
                        .map(|addr| Event::DialFailed { addr })
                        .into_iter()
                        .collect();
                };
                if let Some(addr) = dialed {
                    self.outgoing.insert(connection_id, (peer, addr));
                }
                if num_established.get() == 1 || dialed.is_some() {
                    return vec![Event::Connected { peer, dialed }];
                }
            }
            SwarmEvent::ConnectionClosed {
                peer_id,
                connection_id,
                num_established,
                ..
            } => {
                self.outgoing.remove(&connection_id);
                if num_established == 0 {
                    self.waiting.retain(|_, w| w.peer != peer_id);
                    return transport_key(&peer_id)
                        .map(|peer| Event::Disconnected { peer })
                        .into_iter()
                        .collect();
                }
            }
            SwarmEvent::OutgoingConnectionError { connection_id, .. } => {
                match self.dialing.remove(&connection_id) {
                    Some(Dialing { addr, tcp: false }) => {
                        return self.dial(Dialing { addr, tcp: true });
                    }
                    Some(Dialing { addr, tcp: true }) => return vec![Event::DialFailed { addr }],
                    None => {}
                }
            }
            SwarmEvent::NewListenAddr { address, .. } => {
                // Cada dirección llega dos veces, una por transporte.
                if let Some(addr) = socket_addr(&address).filter(|a| self.listening.insert(*a)) {
                    return vec![Event::Listening { addr }];
                }
            }
            _ => {}
        }
        Vec::new()
    }

    fn message(&mut self, event: request_response::Event<Vec<u8>, Vec<u8>>) -> Vec<Event> {
        use request_response::Event as E;
        match event {
            E::Message {
                peer,
                connection_id,
                message:
                    Message::Request {
                        request_id,
                        request,
                        channel,
                    },
            } => {
                let Some(key) = transport_key(&peer) else {
                    return Vec::new();
                };
                let from_outside = !self.outgoing.contains_key(&connection_id);
                let from_peer = self.waiting.values().filter(|w| w.peer == peer).count();
                let total = self.waiting.values().filter(|w| w.from_outside).count();
                if from_peer >= MAX_WAITING_PER_PEER || (from_outside && total >= MAX_WAITING) {
                    // Soltar `channel` cierra la petición sin respuesta.
                    return Vec::new();
                }
                let id = self.next_id;
                self.next_id += 1;
                self.waiting.insert(
                    id,
                    Waiting {
                        peer,
                        from_outside,
                        request: request_id,
                        channel,
                    },
                );
                vec![Event::Incoming {
                    id,
                    peer: key,
                    body: request,
                }]
            }
            E::Message {
                message:
                    Message::Response {
                        request_id,
                        response,
                    },
                ..
            } => self
                .asked
                .remove(&request_id)
                .map(|id| Event::Response { id, body: response })
                .into_iter()
                .collect(),
            E::OutboundFailure { request_id, .. } => self
                .asked
                .remove(&request_id)
                .map(|id| Event::Failed { id })
                .into_iter()
                .collect(),
            E::InboundFailure { request_id, .. } => {
                self.waiting.retain(|_, w| w.request != request_id);
                Vec::new()
            }
            E::ResponseSent { .. } => Vec::new(),
        }
    }
}

fn multiaddr(addr: SocketAddr, tcp: bool) -> Multiaddr {
    let base = Multiaddr::from(addr.ip());
    if tcp {
        base.with(Protocol::Tcp(addr.port()))
    } else {
        base.with(Protocol::Udp(addr.port())).with(Protocol::QuicV1)
    }
}

fn socket_addr(addr: &Multiaddr) -> Option<SocketAddr> {
    let mut parts = addr.iter();
    let ip = match parts.next()? {
        Protocol::Ip4(ip) => ip.into(),
        Protocol::Ip6(ip) => ip.into(),
        _ => return None,
    };
    match parts.next()? {
        Protocol::Tcp(port) | Protocol::Udp(port) => Some(SocketAddr::new(ip, port)),
        _ => None,
    }
}

/// La llave Ed25519 de un par. `None` si usa otro tipo de llave.
fn transport_key(peer: &PeerId) -> Option<TransportKey> {
    // Un identificador Ed25519 contiene la llave entera, al final. Se recompone y se compara
    // para no aceptar otro formato.
    let bytes = peer.to_bytes();
    let key: TransportKey = *bytes.last_chunk()?;
    (peer_id(&key).as_ref() == Some(peer)).then_some(key)
}

fn peer_id(key: &TransportKey) -> Option<PeerId> {
    let key = identity::ed25519::PublicKey::try_from_bytes(key).ok()?;
    Some(identity::PublicKey::from(key).to_peer_id())
}
