//! Enrutado, middleware de trazas y arranque con cierre ordenado.

use std::future::Future;
use std::time::{Duration, Instant};

use axum::Router;
use axum::extract::{MatchedPath, Request};
use axum::http::Method;
use axum::middleware::{self, Next};
use axum::response::Response;
use tokio::net::TcpListener;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::error::ApiError;
use crate::redact::ClientIp;
use crate::state::AppState;

/// Rutas de la API v1 con su descripción: la OpenAPI sale de aquí, así que no puede faltar
/// ni sobrar una.
pub(crate) fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(crate::info::get_info))
        .routes(routes!(crate::ingest::post_event))
        .routes(routes!(crate::event::get_event))
        .routes(routes!(crate::thread::get_thread))
        .routes(routes!(crate::feed::get_feed))
        .routes(routes!(crate::account::get_following_feed))
        .routes(routes!(crate::account::get_account))
        .routes(routes!(crate::account::get_account_events))
        .routes(routes!(crate::account::get_account_devices))
        .routes(routes!(crate::account::get_following))
        .routes(routes!(crate::account::get_mine))
        .routes(routes!(crate::activity::get_open_zones))
        .routes(routes!(crate::activity::get_zone))
        .routes(routes!(crate::moderation::get_reports))
        .routes(routes!(crate::moderation::get_actions))
        .routes(routes!(crate::moderation::dismiss_reports))
        .routes(routes!(crate::media::put_media, crate::media::get_media))
}

/// Router de la API v1.
pub fn app(state: AppState) -> Router {
    Router::from(routes())
        .method_not_allowed_fallback(|| async { ApiError::method_not_allowed() })
        .fallback(|| async { ApiError::not_found() })
        .layer(middleware::from_fn_with_state(
            state.clone(),
            crate::limits::by_address,
        ))
        .layer(middleware::from_fn(trace))
        .with_state(state)
}

/// Nombre del método para las trazas. HTTP admite métodos inventados, que serían texto
/// libre del cliente: se agrupan en `OTHER`.
fn method_label(method: &Method) -> &'static str {
    match *method {
        Method::GET => "GET",
        Method::POST => "POST",
        Method::PUT => "PUT",
        Method::DELETE => "DELETE",
        Method::HEAD => "HEAD",
        Method::OPTIONS => "OPTIONS",
        Method::PATCH => "PATCH",
        Method::CONNECT => "CONNECT",
        Method::TRACE => "TRACE",
        _ => "OTHER",
    }
}

/// Traza de cada petición.
async fn trace(req: Request, next: Next) -> Response {
    let method = method_label(req.method());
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
        tracing::error!(method, %route, status = status.as_u16(), latency_ms, "request");
    } else {
        tracing::info!(method, %route, status = status.as_u16(), latency_ms, "request");
    }
    response
}

/// Sirve la API en `listener` hasta que `shutdown` se resuelva. Después deja de aceptar
/// conexiones y espera a las peticiones en curso como mucho `grace`.
pub async fn serve<F>(
    listener: TcpListener,
    state: AppState,
    shutdown: F,
    grace: Duration,
) -> std::io::Result<()>
where
    F: Future<Output = ()> + Send + 'static,
{
    serve_router(listener, app(state), shutdown, grace).await
}

/// Como [`serve`], con un router dado. La información de conexión que reciben los
/// manejadores es `ConnectInfo<ClientIp>`, nunca la dirección del par (I-4).
pub async fn serve_router<F>(
    listener: TcpListener,
    router: Router,
    shutdown: F,
    grace: Duration,
) -> std::io::Result<()>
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
        router.into_make_service_with_connect_info::<ClientIp>(),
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
