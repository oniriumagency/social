//! Tipos que se redactan solos al registrarse.
//!
//! La regla de `docs/10` §5 se aplica por tipo: un valor sensible se envuelve en uno de
//! estos tipos en cuanto entra en la pasarela, y su `Debug` y su `Display` nunca muestran
//! el contenido. No implementan `Serialize`, así que tampoco pueden salir en una respuesta
//! ni en un campo JSON de las trazas por accidente.

use std::fmt;
use std::net::{IpAddr, SocketAddr};

use axum::extract::connect_info::Connected;
use axum::serve::IncomingStream;
use tokio::net::TcpListener;

/// Texto que se muestra en lugar de un secreto.
pub const REDACTED_SECRET: &str = "[secreto redactado]";
/// Texto que se muestra en lugar de una IP.
pub const REDACTED_IP: &str = "[ip redactada]";

/// Un secreto: credenciales, llaves de servicio, cadenas de conexión.
pub struct Secret<T>(T);

impl<T> Secret<T> {
    /// Envuelve un valor secreto.
    pub const fn new(value: T) -> Self {
        Self(value)
    }

    /// Acceso explícito al valor. Quien lo llama responde de no registrarlo.
    pub const fn expose(&self) -> &T {
        &self.0
    }
}

impl<T> fmt::Debug for Secret<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(REDACTED_SECRET)
    }
}

impl<T> fmt::Display for Secret<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(REDACTED_SECRET)
    }
}

/// IP del cliente. Solo vive en memoria, para limitar frecuencia (I-4); nunca se registra.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClientIp(IpAddr);

impl ClientIp {
    /// Dirección, para el limitador de frecuencia. Quien la llama responde de no registrarla.
    pub const fn expose(&self) -> IpAddr {
        self.0
    }
}

impl From<SocketAddr> for ClientIp {
    fn from(addr: SocketAddr) -> Self {
        Self(addr.ip())
    }
}

/// La información de conexión de axum es directamente `ClientIp`: la dirección del par
/// nunca entra en la petición con un tipo que se pueda registrar.
impl Connected<IncomingStream<'_, TcpListener>> for ClientIp {
    fn connect_info(stream: IncomingStream<'_, TcpListener>) -> Self {
        Self::from(*stream.remote_addr())
    }
}

impl From<IpAddr> for ClientIp {
    fn from(ip: IpAddr) -> Self {
        Self(ip)
    }
}

impl fmt::Debug for ClientIp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(REDACTED_IP)
    }
}

impl fmt::Display for ClientIp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(REDACTED_IP)
    }
}
