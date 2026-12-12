//! Binario de la pasarela.

use std::process::ExitCode;

use social_gateway::server::shutdown_signal;
use social_gateway::{Config, serve, telemetry};

#[tokio::main]
async fn main() -> ExitCode {
    let config = match Config::from_env() {
        Ok(c) => c,
        Err(err) => {
            // Sin trazas todavía: el error va a la salida de errores.
            eprintln!("{err}");
            return ExitCode::FAILURE;
        }
    };
    telemetry::init(&config);
    let listener = match tokio::net::TcpListener::bind(config.bind).await {
        Ok(l) => l,
        Err(err) => {
            tracing::error!(code = "E_BIND", error = %err.kind(), "cannot bind listen address");
            return ExitCode::FAILURE;
        }
    };
    tracing::info!(
        port = config.bind.port(),
        version = env!("CARGO_PKG_VERSION"),
        "gateway listening"
    );
    match serve(listener, shutdown_signal(), config.shutdown_grace).await {
        Ok(()) => {
            tracing::info!("gateway stopped");
            ExitCode::SUCCESS
        }
        Err(err) => {
            tracing::error!(code = "E_INTERNAL", error = %err.kind(), "server error");
            ExitCode::FAILURE
        }
    }
}
