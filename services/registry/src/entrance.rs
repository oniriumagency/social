//! La entrada de la app a la lista (`docs/06` §11.10, ADR-042): baja el último corte de un
//! grupo, entrega entradas nuevas, y deja y recoge invitaciones cifradas.
//!
//! Solo escucha en este mismo equipo. Lo que llega de fuera lo trae Tor (ADR-032, F1-T34),
//! así que aquí nunca se ve de qué dirección viene cada alta (I-4). Tampoco se escribe
//! ningún registro de las peticiones.

use std::collections::BTreeMap;
use std::io;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, ready};
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes, to_bytes};
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::serve::Listener;
use social_core::list::Group;
use social_core::{ErrorCode, PARCEL_LEN, decode_key};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, watch};
use tokio::time::Sleep;

use crate::node::{Clock, MAX_NEW_ENTRY, Node, NodeError};
use crate::parcels::MAX_PARCELS;
use crate::{Kept, Registry, RegistryError};

/// El nodo encendido, o `None` mientras el portero se vuelve a abrir.
pub type CurrentNode = watch::Receiver<Option<Arc<Node>>>;

const MAX_CONNECTIONS: usize = 256;
/// Una conexión se cierra pasado este tiempo, haga lo que haga: por Tor no se sabe quién la
/// abrió, así que no se puede frenar solo a quien abusa.
const LIFETIME: Duration = Duration::from_secs(300);
/// Entradas que se atienden a la vez. Las demás esperan su turno.
const WORKERS: usize = 4;
/// Paquetes que se guardan o se leen a la vez.
const PORTERS: usize = 4;

const NOT_FOUND: &str = "E_NOT_FOUND";
const METHOD: &str = "E_METHOD_NOT_ALLOWED";
const INTERNAL: &str = "E_INTERNAL";
const PARCEL_SIZE: &str = "E_PARCEL_SIZE";
const BOX_TAKEN: &str = "E_BOX_TAKEN";
const BOXES_FULL: &str = "E_BOXES_FULL";

struct Entrance {
    registry: Arc<Registry>,
    node: CurrentNode,
    clock: Clock,
    workers: Arc<Semaphore>,
    porters: Semaphore,
    /// El último corte servido de cada grupo: puede pesar 8 MiB y lo piden todos.
    cuts: Mutex<BTreeMap<Group, ([u8; 32], Bytes)>>,
}

/// Atiende a la app en `listener` hasta que se cancela.
///
/// # Errors
/// `listener` no es de este mismo equipo, o falló.
pub async fn serve_entrance(
    listener: TcpListener,
    registry: Arc<Registry>,
    node: CurrentNode,
    clock: Clock,
) -> io::Result<()> {
    if !listener.local_addr()?.ip().is_loopback() {
        return Err(io::Error::other(
            "la entrada solo escucha en este mismo equipo",
        ));
    }
    let state = Arc::new(Entrance {
        registry,
        node,
        clock,
        workers: Arc::new(Semaphore::new(WORKERS)),
        porters: Semaphore::new(PORTERS),
        cuts: Mutex::default(),
    });
    let router = Router::new()
        .route("/v1/list/cuts/{group}", get(last_cut))
        .route("/v1/list/entries", post(new_entry))
        .route("/v1/invites/{box}", put(leave_parcel).get(take_parcel))
        .method_not_allowed_fallback(|| async { error(METHOD) })
        .fallback(|| async { error(NOT_FOUND) })
        .with_state(state);
    let listener = Limited {
        listener,
        places: Arc::new(Semaphore::new(MAX_CONNECTIONS)),
    };
    axum::serve(listener, router).await
}

/// El último corte confirmado de un grupo, entero: pedir solo una parte diría cuál interesa.
async fn last_cut(State(state): State<Arc<Entrance>>, Path(group): Path<String>) -> Response {
    let Some(group) = Group::parse(&group) else {
        return error(NOT_FOUND);
    };
    match state.last_cut(group).await {
        Ok(Some(raw)) => json(StatusCode::OK, raw),
        Ok(None) => error(NOT_FOUND),
        Err(e) => error(e.code()),
    }
}

/// Consigue la confirmación de una entrada nueva y la devuelve confirmada. Repetir la misma
/// petición devuelve lo mismo.
async fn new_entry(State(state): State<Arc<Entrance>>, body: Body) -> Response {
    // Si falla porque la conexión se cortó, nadie lee la respuesta.
    let Ok(raw) = to_bytes(body, MAX_NEW_ENTRY).await else {
        return error(ErrorCode::EntryTooLarge.as_str());
    };
    let Ok(turn) = Arc::clone(&state.workers).acquire_owned().await else {
        return error(INTERNAL);
    };
    let Some(node) = state.node.borrow().clone() else {
        return error(NodeError::Behind.code());
    };
    // En otra tarea, para terminar de repartirla aunque se corte la conexión.
    let published = tokio::spawn(async move {
        let _turn = turn;
        node.publish(&raw).await
    });
    match published.await {
        Ok(Ok(raw)) => json(StatusCode::OK, raw.into()),
        Ok(Err(e)) => error(e.code()),
        Err(_) => error(INTERNAL),
    }
}

/// Deja un paquete hasta que venza. Repetir la misma petición devuelve lo mismo.
async fn leave_parcel(
    State(state): State<Arc<Entrance>>,
    Path(name): Path<String>,
    body: Body,
) -> Response {
    let Ok(name) = decode_key(&name) else {
        return error(NOT_FOUND);
    };
    let Ok(parcel) = to_bytes(body, PARCEL_LEN).await else {
        return error(PARCEL_SIZE);
    };
    let Ok(_turn) = state.porters.acquire().await else {
        return error(INTERNAL);
    };
    let kept = state
        .registry
        .keep_parcel(&name, &parcel, (state.clock)(), Some(MAX_PARCELS))
        .await;
    match kept {
        Ok(Kept::Stored) => StatusCode::NO_CONTENT.into_response(),
        Ok(Kept::WrongSize) => error(PARCEL_SIZE),
        Ok(Kept::Taken) => error(BOX_TAKEN),
        Ok(Kept::Full) => error(BOXES_FULL),
        Err(e) => error(e.code()),
    }
}

/// El paquete con ese nombre. Solo quien tiene el código puede calcular el nombre.
async fn take_parcel(State(state): State<Arc<Entrance>>, Path(name): Path<String>) -> Response {
    let Ok(name) = decode_key(&name) else {
        return error(NOT_FOUND);
    };
    let Ok(_turn) = state.porters.acquire().await else {
        return error(INTERNAL);
    };
    match state.registry.parcel(&name, (state.clock)()).await {
        Ok(Some(parcel)) => {
            ([(header::CONTENT_TYPE, "application/octet-stream")], parcel).into_response()
        }
        Ok(None) => error(NOT_FOUND),
        Err(e) => error(e.code()),
    }
}

impl Entrance {
    async fn last_cut(&self, group: Group) -> Result<Option<Bytes>, RegistryError> {
        let Some(id) = self.registry.last_cut(group).await? else {
            return Ok(None);
        };
        let kept = self.kept().get(&group).cloned();
        if let Some((_, raw)) = kept.filter(|(kept, _)| *kept == id) {
            return Ok(Some(raw));
        }
        let Some(raw) = self.registry.entry(&id).await?.map(Bytes::from) else {
            return Ok(None);
        };
        self.kept().insert(group, (id, raw.clone()));
        Ok(Some(raw))
    }

    fn kept(&self) -> std::sync::MutexGuard<'_, BTreeMap<Group, ([u8; 32], Bytes)>> {
        self.cuts.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn json(status: StatusCode, body: Bytes) -> Response {
    (status, [(header::CONTENT_TYPE, "application/json")], body).into_response()
}

/// Respuesta de error, con la forma de `docs/06` §6. `code` es siempre un código estable,
/// también si lo dio otro nodo: `node::wire` no admite otra cosa.
fn error(code: &str) -> Response {
    let status = status(code);
    let message = status.canonical_reason().unwrap_or_default();
    let body = format!(r#"{{"error":{{"code":"{code}","message":"{message}"}}}}"#);
    json(status, body.into())
}

fn status(code: &str) -> StatusCode {
    match code {
        NOT_FOUND => StatusCode::NOT_FOUND,
        METHOD => StatusCode::METHOD_NOT_ALLOWED,
        INTERNAL => StatusCode::INTERNAL_SERVER_ERROR,
        "E_ENTRY_TOO_LARGE" => StatusCode::PAYLOAD_TOO_LARGE,
        BOX_TAKEN => StatusCode::CONFLICT,
        // Vale repetir la misma petición más tarde.
        BOXES_FULL => StatusCode::SERVICE_UNAVAILABLE,
        // No es culpa de la entrada: vale repetir la misma más tarde.
        "E_DB"
        | "E_DB_CORRUPT"
        | "E_LIST_INCOMPLETE"
        | "E_NODE_BEHIND"
        | "E_NOT_WITNESS"
        | "E_WITNESSES_UNAVAILABLE"
        | "E_WITNESS_SET_RETIRED" => StatusCode::SERVICE_UNAVAILABLE,
        _ => StatusCode::BAD_REQUEST,
    }
}

/// Un `TcpListener` que limita cuántas conexiones hay y cuánto dura cada una.
struct Limited {
    listener: TcpListener,
    places: Arc<Semaphore>,
}

impl Listener for Limited {
    type Io = Connection;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        // El semáforo nunca se cierra: si no hay sitio, espera.
        let place = Arc::clone(&self.places).acquire_owned().await.ok();
        // Reintenta por su cuenta si falla, como el de axum sin límites.
        let (stream, addr) = Listener::accept(&mut self.listener).await;
        let connection = Connection {
            stream,
            end: Box::pin(tokio::time::sleep(LIFETIME)),
            _place: place,
        };
        (connection, addr)
    }

    fn local_addr(&self) -> io::Result<Self::Addr> {
        self.listener.local_addr()
    }
}

struct Connection {
    stream: TcpStream,
    end: Pin<Box<Sleep>>,
    _place: Option<OwnedSemaphorePermit>,
}

impl Connection {
    fn poll_alive(&mut self, cx: &mut Context<'_>) -> io::Result<()> {
        match self.end.as_mut().poll(cx) {
            Poll::Ready(()) => Err(io::ErrorKind::TimedOut.into()),
            Poll::Pending => Ok(()),
        }
    }
}

impl AsyncRead for Connection {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        self.poll_alive(cx)?;
        Pin::new(&mut self.stream).poll_read(cx, buf)
    }
}

impl AsyncWrite for Connection {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        self.poll_alive(cx)?;
        Pin::new(&mut self.stream).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.poll_alive(cx)?;
        ready!(Pin::new(&mut self.stream).poll_flush(cx))?;
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use tokio::io::AsyncReadExt;

    /// Quien abre una conexión y se calla no la conserva.
    #[tokio::test]
    async fn a_silent_connection_ends() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let _client = TcpStream::connect(listener.local_addr().unwrap())
            .await
            .unwrap();
        let (stream, _) = listener.accept().await.unwrap();
        let mut connection = Connection {
            stream,
            end: Box::pin(tokio::time::sleep(Duration::from_millis(20))),
            _place: None,
        };
        let ended = connection.read_u8().await.unwrap_err();
        assert_eq!(ended.kind(), io::ErrorKind::TimedOut);
    }
}
