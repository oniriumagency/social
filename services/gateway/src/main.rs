//! Binario de la pasarela.
//!
//! - `social-gateway`: sirve la API. Exige el esquema al día y mantiene las particiones.
//! - `social-gateway migrate`: aplica las migraciones pendientes y termina (`pnpm db:migrate`).

use std::process::ExitCode;

use social_gateway::server::shutdown_signal;
use social_gateway::{Config, DbConfig, DbError, db, partitions, serve, telemetry};

#[derive(Clone, Copy)]
enum Command {
    Serve,
    Migrate,
}

#[tokio::main]
async fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let command = match (args.next().as_deref(), args.next()) {
        (None, None) => Command::Serve,
        (Some("migrate"), None) => Command::Migrate,
        _ => {
            eprintln!("E_USAGE: uso: social-gateway [migrate]");
            return ExitCode::from(2);
        }
    };

    let (config, db_config) = match (Config::from_env(), DbConfig::from_env()) {
        (Ok(c), Ok(d)) => (c, d),
        (Err(err), _) => {
            // Sin trazas todavía: el error va a la salida de errores.
            eprintln!("{err}");
            return ExitCode::FAILURE;
        }
        (_, Err(err)) => {
            eprintln!("{err}");
            return ExitCode::FAILURE;
        }
    };
    telemetry::init(&config);

    let pool = match db_config.connect().await {
        Ok(pool) => pool,
        Err(err) => return fail(&err, "cannot connect to the database"),
    };

    match command {
        Command::Migrate => match db::migrate(&pool).await {
            Ok(()) => {
                tracing::info!("migrations applied");
                ExitCode::SUCCESS
            }
            Err(err) => fail(&err, "migration failed"),
        },
        Command::Serve => run_server(config, pool).await,
    }
}

async fn run_server(config: Config, pool: sqlx::PgPool) -> ExitCode {
    if let Err(err) = db::check_schema(&pool).await {
        return fail(&err, "database schema is not up to date");
    }
    match partitions::ensure(&pool, partitions::now_unix()).await {
        Ok(created) => tracing::info!(created, "post_zones partitions ensured"),
        Err(err) => return fail(&err, "cannot ensure post_zones partitions"),
    }
    let maintenance = tokio::spawn(partitions::maintain(pool.clone()));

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
    let result = serve(listener, shutdown_signal(), config.shutdown_grace).await;
    maintenance.abort();
    pool.close().await;
    match result {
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

fn fail(err: &DbError, message: &'static str) -> ExitCode {
    tracing::error!(code = err.code, error = %err.detail, "{message}");
    ExitCode::FAILURE
}
