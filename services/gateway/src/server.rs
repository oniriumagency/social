//! Enrutado, middleware de trazas y arranque con cierre ordenado.

use std::future::Future;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use axum::Router;
use axum::extract::{ConnectInfo, MatchedPath, Request};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::get;
use tokio::net::TcpListener;

use crate::error::ApiError;
use crate::info::get_info;
use crate::redact::ClientIp;

/// Router de la API v1.
pub fn app() -> Router {
    Router::new()
        .route("/v1/info", get(get_info))
        .method_not_allowed_fallback(|| async { ApiError::method_not_allowed() })
        .fallback(|| async { ApiError::not_found() })
        .layer(middleware::from_fn(trace))
}

/// Traza de cada petición, y paso de la IP a un tipo que se redacta solo.
async fn trace(mut req: Request, next: Next) -> Response {
    // La IP solo queda disponible como `ClientIp`, que nunca se puede registrar (I-4).
    if let Some(ConnectInfo(addr)) = req.extensions_mut().remove::<ConnectInfo<SocketAddr>>() {
        req.extensions_mut().insert(ClientIp::from(addr));
    }
    let method = req.method().clone();
    // Solo la plantilla de la ruta: la ruta real o la consulta podrían llevar identificadores.
    let route = req
        .extensions()
        .get::<MatchedPath>()
        .map_or_else(|| "(none)".to_owned(), |p| p.as_str().to_owned());
    let started = Instant::now();
    let response = next.run(req).await;
    let status = response.status();
    let latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    if status.is_server_error() {
        tracing::error!(%method, %route, status = status.as_u16(), latency_ms, "request");
    } else {
        tracing::info!(%method, %route, status = status.as_u16(), latency_ms, "request");
    }
    response
}

/// Sirve la API en `listener` hasta que `shutdown` se resuelva. Después deja de aceptar
/// conexiones y espera a las peticiones en curso como mucho `grace`.
pub async fn serve<F>(listener: TcpListener, shutdown: F, grace: Duration) -> std::io::Result<()>
where
    F: Future<Output = ()> + Send + 'static,
{
    let (signalled_tx, signalled_rx) = tokio::sync::oneshot::channel::<()>();
    let signal = async move {
        shutdown.await;
        tracing::info!("shutdown requested");
        let _ = signalled_tx.send(());
    };
    let server = axum::serve(
        listener,
        app().into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(signal)
    .into_future();
    tokio::pin!(server);
    tokio::select! {
        res = &mut server => res,
        _ = async {
            // Si el canal se cierra sin señal, el servidor ya terminó por su cuenta.
            if signalled_rx.await.is_ok() {
                tokio::time::sleep(grace).await;
            } else {
                std::future::pending::<()>().await;
            }
        } => {
            tracing::warn!(grace_secs = grace.as_secs(), "shutdown grace expired, closing open connections");
            Ok(())
        }
    }
}

/// Futuro que se resuelve con Ctrl+C o, en Unix, con SIGTERM.
pub async fn shutdown_signal() {
    let ctrl_c = async {
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
}
