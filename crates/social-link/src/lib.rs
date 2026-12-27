//! Canal local entre el administrador, que comprueba y guarda, y el portero, que habla con
//! otros nodos (ADR-031, `docs/08` §3.1).
//!
//! Cada mensaje viaja en un marco: 4 bytes con la longitud (sin signo, el byte alto
//! primero), 1 byte con el tipo y los campos. Los dos lados tratan lo que llega como dato
//! hostil: longitudes con tope, ningún byte sobrante y ningún tipo desconocido.
//!
//! El formato no menciona la biblioteca de red, para poder cambiarla sin tocar el
//! administrador. No lleva secretos ni la dirección de quien se conecta (I-3, I-4).

use std::fmt;
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

/// Tope del contenido de una petición o una respuesta entre nodos.
pub const MAX_BODY_BYTES: usize = 1024 * 1024;
/// Tope de un marco sin su longitud: el contenido más el tipo y los campos fijos.
pub const MAX_FRAME_BYTES: usize = MAX_BODY_BYTES + 64;
/// Tope de direcciones en las que escucha el portero.
pub const MAX_LISTEN: usize = 8;

/// Llave pública con la que el portero de un nodo cifra sus conexiones. No es la llave del
/// nodo: cambia cada vez que el portero arranca.
pub type TransportKey = [u8; 32];

/// Lo que el administrador ordena al portero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Abre la red. Hasta recibirla, el portero no escucha ni llama a nadie.
    Start {
        /// Direcciones en las que escucha. Vacía, si solo llama.
        listen: Vec<SocketAddr>,
        /// Conexiones que abren otros nodos, a la vez, como máximo. Cada una puede ocupar
        /// unos 4 MiB. Las que pide `Dial` no gastan estas plazas.
        max_incoming: u16,
    },
    /// Llama a otro nodo. La respuesta es `Connected` o `DialFailed`. Repetirla mientras está
    /// en curso o ya conectada no abre otra conexión; en curso, hay una sola respuesta.
    Dial { addr: SocketAddr },
    /// Envía una petición a un nodo conectado. La respuesta es `Response` o `Failed`.
    Request {
        id: u64,
        peer: TransportKey,
        body: Vec<u8>,
    },
    /// Contesta una petición recibida con `Incoming`.
    Respond { id: u64, body: Vec<u8> },
    /// Cierra una petición recibida sin contestarla.
    Refuse { id: u64 },
    /// Corta la conexión con un nodo.
    Disconnect { peer: TransportKey },
}

/// Lo que el portero cuenta al administrador.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// Primer mensaje: el portero está vivo y esta es su llave de transporte.
    Ready { key: TransportKey },
    /// Escucha en esta dirección propia.
    Listening { addr: SocketAddr },
    /// No pudo escuchar en una de las direcciones pedidas, al menos por uno de los dos
    /// transportes. Si el otro funciona, llega también `Listening`.
    ListenFailed { addr: SocketAddr },
    /// No pudo conectar con una dirección pedida con `Dial`.
    DialFailed { addr: SocketAddr },
    /// Hay conexión con este nodo. Todavía no se sabe quién es: lo comprueba el
    /// administrador. Se repite si un `Dial` acaba en un nodo que ya estaba conectado.
    Connected {
        /// Llave de transporte del otro nodo.
        peer: TransportKey,
        /// La dirección del `Dial` que abrió la conexión. `None` si llamó el otro nodo; de
        /// quien llama no se dice la dirección (I-4).
        dialed: Option<SocketAddr>,
    },
    /// Ya no hay conexión con este nodo.
    Disconnected { peer: TransportKey },
    /// Un nodo hizo una petición.
    Incoming {
        id: u64,
        peer: TransportKey,
        body: Vec<u8>,
    },
    /// Llegó la respuesta a una petición propia.
    Response { id: u64, body: Vec<u8> },
    /// Una petición propia se quedó sin respuesta.
    Failed { id: u64 },
}

/// Error del canal. No incluye contenido.
#[derive(Debug)]
pub enum LinkError {
    /// El marco no cumple el formato.
    Malformed(&'static str),
    /// Falló la lectura o la escritura, o el otro programa se cerró a mitad de un marco.
    Io(io::Error),
}

impl LinkError {
    /// Código estable del error.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Malformed(_) => "E_LINK_MALFORMED",
            Self::Io(_) => "E_LINK_IO",
        }
    }
}

impl fmt::Display for LinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(why) => write!(f, "{}: {why}", self.code()),
            Self::Io(e) => write!(f, "{}: {e}", self.code()),
        }
    }
}

impl std::error::Error for LinkError {}

impl From<io::Error> for LinkError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

/// Un mensaje que viaja por el canal.
pub trait Message: Sized {
    /// Bytes del marco, sin su longitud.
    fn encode(&self) -> Vec<u8>;
    /// Lee un marco completo.
    ///
    /// # Errors
    /// [`LinkError::Malformed`] si falta o sobra algo, o si el tipo no existe.
    fn decode(frame: &[u8]) -> Result<Self, LinkError>;
}

/// Comprueba la longitud que anuncia un marco antes de reservar memoria para él.
///
/// # Errors
/// [`LinkError::Malformed`] si es cero o pasa de [`MAX_FRAME_BYTES`].
pub fn frame_len(header: [u8; 4]) -> Result<usize, LinkError> {
    match usize::try_from(u32::from_be_bytes(header)) {
        Ok(n) if (1..=MAX_FRAME_BYTES).contains(&n) => Ok(n),
        _ => Err(LinkError::Malformed("longitud del marco")),
    }
}

/// Bytes completos de un mensaje, con su longitud delante.
///
/// # Errors
/// [`LinkError::Malformed`] si el mensaje pasa de los topes.
pub fn to_frame(message: &impl Message) -> Result<Vec<u8>, LinkError> {
    let payload = message.encode();
    let header = u32::try_from(payload.len())
        .map_err(|_| LinkError::Malformed("longitud del marco"))?
        .to_be_bytes();
    frame_len(header)?;
    let mut out = Vec::with_capacity(4 + payload.len());
    out.extend_from_slice(&header);
    out.extend_from_slice(&payload);
    Ok(out)
}

/// Escribe un mensaje y vacía el búfer.
///
/// # Errors
/// [`LinkError::Malformed`] si pasa de los topes; [`LinkError::Io`] si falla la escritura.
pub fn write(out: &mut impl Write, message: &impl Message) -> Result<(), LinkError> {
    out.write_all(&to_frame(message)?)?;
    out.flush()?;
    Ok(())
}

/// Lee el mensaje siguiente. `None` si el otro programa cerró el canal entre dos marcos.
///
/// # Errors
/// [`LinkError::Malformed`] si no cumple el formato; [`LinkError::Io`] si se corta a mitad.
pub fn read<M: Message>(input: &mut impl Read) -> Result<Option<M>, LinkError> {
    let mut header = [0u8; 4];
    let first = loop {
        match input.read(&mut header) {
            Ok(n) => break n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e.into()),
        }
    };
    if first == 0 {
        return Ok(None);
    }
    input.read_exact(&mut header[first..])?;
    let mut frame = vec![0u8; frame_len(header)?];
    input.read_exact(&mut frame)?;
    M::decode(&frame).map(Some)
}

impl Message for Command {
    fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Self::Start {
                listen,
                max_incoming,
            } => {
                out.push(1);
                out.extend_from_slice(&max_incoming.to_be_bytes());
                for addr in listen {
                    put_addr(&mut out, addr);
                }
            }
            Self::Dial { addr } => {
                out.push(2);
                put_addr(&mut out, addr);
            }
            Self::Request { id, peer, body } => {
                out.push(3);
                out.extend_from_slice(&id.to_be_bytes());
                out.extend_from_slice(peer);
                out.extend_from_slice(body);
            }
            Self::Respond { id, body } => {
                out.push(4);
                out.extend_from_slice(&id.to_be_bytes());
                out.extend_from_slice(body);
            }
            Self::Refuse { id } => {
                out.push(5);
                out.extend_from_slice(&id.to_be_bytes());
            }
            Self::Disconnect { peer } => {
                out.push(6);
                out.extend_from_slice(peer);
            }
        }
        out
    }

    fn decode(frame: &[u8]) -> Result<Self, LinkError> {
        let mut r = Reader(frame);
        let message = match r.byte()? {
            1 => {
                let max_incoming = u16::from_be_bytes(r.array()?);
                let mut listen = Vec::new();
                while !r.0.is_empty() {
                    if listen.len() == MAX_LISTEN {
                        return Err(LinkError::Malformed("demasiadas direcciones"));
                    }
                    listen.push(r.addr()?);
                }
                Self::Start {
                    listen,
                    max_incoming,
                }
            }
            2 => Self::Dial { addr: r.addr()? },
            3 => Self::Request {
                id: r.id()?,
                peer: r.array()?,
                body: r.body()?,
            },
            4 => Self::Respond {
                id: r.id()?,
                body: r.body()?,
            },
            5 => Self::Refuse { id: r.id()? },
            6 => Self::Disconnect { peer: r.array()? },
            _ => return Err(LinkError::Malformed("tipo desconocido")),
        };
        r.end()?;
        Ok(message)
    }
}

impl Message for Event {
    fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Self::Ready { key } => {
                out.push(1);
                out.extend_from_slice(key);
            }
            Self::Listening { addr } => {
                out.push(2);
                put_addr(&mut out, addr);
            }
            Self::ListenFailed { addr } => {
                out.push(3);
                put_addr(&mut out, addr);
            }
            Self::DialFailed { addr } => {
                out.push(4);
                put_addr(&mut out, addr);
            }
            Self::Connected { peer, dialed } => {
                out.push(5);
                out.extend_from_slice(peer);
                if let Some(addr) = dialed {
                    put_addr(&mut out, addr);
                }
            }
            Self::Disconnected { peer } => {
                out.push(6);
                out.extend_from_slice(peer);
            }
            Self::Incoming { id, peer, body } => {
                out.push(7);
                out.extend_from_slice(&id.to_be_bytes());
                out.extend_from_slice(peer);
                out.extend_from_slice(body);
            }
            Self::Response { id, body } => {
                out.push(8);
                out.extend_from_slice(&id.to_be_bytes());
                out.extend_from_slice(body);
            }
            Self::Failed { id } => {
                out.push(9);
                out.extend_from_slice(&id.to_be_bytes());
            }
        }
        out
    }

    fn decode(frame: &[u8]) -> Result<Self, LinkError> {
        let mut r = Reader(frame);
        let message = match r.byte()? {
            1 => Self::Ready { key: r.array()? },
            2 => Self::Listening { addr: r.addr()? },
            3 => Self::ListenFailed { addr: r.addr()? },
            4 => Self::DialFailed { addr: r.addr()? },
            5 => Self::Connected {
                peer: r.array()?,
                dialed: if r.0.is_empty() {
                    None
                } else {
                    Some(r.addr()?)
                },
            },
            6 => Self::Disconnected { peer: r.array()? },
            7 => Self::Incoming {
                id: r.id()?,
                peer: r.array()?,
                body: r.body()?,
            },
            8 => Self::Response {
                id: r.id()?,
                body: r.body()?,
            },
            9 => Self::Failed { id: r.id()? },
            _ => return Err(LinkError::Malformed("tipo desconocido")),
        };
        r.end()?;
        Ok(message)
    }
}

/// Dirección: 4 o 6, los bytes de la IP y el puerto. La zona y el flujo de IPv6 no viajan.
fn put_addr(out: &mut Vec<u8>, addr: &SocketAddr) {
    match addr.ip() {
        IpAddr::V4(ip) => {
            out.push(4);
            out.extend_from_slice(&ip.octets());
        }
        IpAddr::V6(ip) => {
            out.push(6);
            out.extend_from_slice(&ip.octets());
        }
    }
    out.extend_from_slice(&addr.port().to_be_bytes());
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn array<const N: usize>(&mut self) -> Result<[u8; N], LinkError> {
        let (head, rest) = self
            .0
            .split_first_chunk::<N>()
            .ok_or(LinkError::Malformed("marco incompleto"))?;
        self.0 = rest;
        Ok(*head)
    }

    fn byte(&mut self) -> Result<u8, LinkError> {
        self.array::<1>().map(|[b]| b)
    }

    fn id(&mut self) -> Result<u64, LinkError> {
        self.array().map(u64::from_be_bytes)
    }

    fn addr(&mut self) -> Result<SocketAddr, LinkError> {
        let ip = match self.byte()? {
            4 => IpAddr::V4(Ipv4Addr::from(self.array::<4>()?)),
            6 => IpAddr::V6(Ipv6Addr::from(self.array::<16>()?)),
            _ => return Err(LinkError::Malformed("dirección")),
        };
        Ok(SocketAddr::new(ip, u16::from_be_bytes(self.array()?)))
    }

    /// El resto del marco.
    fn body(&mut self) -> Result<Vec<u8>, LinkError> {
        if self.0.len() > MAX_BODY_BYTES {
            return Err(LinkError::Malformed("contenido demasiado grande"));
        }
        Ok(std::mem::take(&mut self.0).to_vec())
    }

    fn end(&self) -> Result<(), LinkError> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(LinkError::Malformed("bytes sobrantes"))
        }
    }
}
