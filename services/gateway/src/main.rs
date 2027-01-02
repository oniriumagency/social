//! Binario de la pasarela.
//!
//! - `social-gateway`: sirve la API. Exige el esquema al día y mantiene las particiones.
//! - `social-gateway migrate`: aplica las migraciones pendientes y termina (`pnpm db:migrate`).
//! - `social-gateway zones <carpeta>`: carga el catálogo de zonas y termina (`pnpm db:zones`).
//! - `social-gateway decode-image`: descodifica la imagen de su entrada. Lo arranca la propia
//!   pasarela para no hacerlo en su proceso (ADR-053).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use social_gateway::limits::Limiter;
use social_gateway::media::Media;
use social_gateway::server::shutdown_signal;
use social_gateway::{
    AppState, Config, DbConfig, DbError, Keys, activity, db, media, partitions, serve, telemetry,
    zones,
};

enum Command {
    Serve,
    Migrate,
    Zones(PathBuf),
}

#[tokio::main]
async fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let command = match (args.next().as_deref(), args.next(), args.next()) {
        (None, None, None) => Command::Serve,
        (Some("migrate"), None, None) => Command::Migrate,
        // Antes de leer la configuración: ese proceso no recibe ninguna.
        (Some(media::DECODE_COMMAND), None, None) => return media::decode_stdin(),
        (Some("zones"), Some(dir), None) => Command::Zones(dir.into()),
        _ => {
            eprintln!("E_USAGE: uso: social-gateway [migrate | zones <carpeta>]");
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
        Command::Zones(dir) => {
            if let Err(err) = db::check_schema(&pool).await {
                return fail(&err, "cannot prepare the database");
            }
            match zones::load(&pool, &dir).await {
                Ok(done) => {
                    tracing::info!(catalog = done.catalog, zones = done.zones, "zones loaded");
                    ExitCode::SUCCESS
                }
                Err(err) => fail(&err, "cannot load the zone catalog"),
            }
        }
        Command::Serve => run_server(config, pool).await,
    }
}

async fn run_server(config: Config, pool: sqlx::PgPool) -> ExitCode {
    let maintenance = match partitions::start(&pool, partitions::MAINTENANCE_INTERVAL).await {
        Ok(handle) => handle,
        Err(err) => return fail(&err, "cannot prepare the database"),
    };

    let media = match &config.media_dir {
        None => None,
        Some(dir) => match media_store(dir).await {
            Ok(media) => Some(media),
            Err(err) => {
                tracing::error!(code = "E_MEDIA_STORAGE", error = %err.kind(), "cannot use the image folder");
                return ExitCode::FAILURE;
            }
        },
    };
    let cleaning = media
        .clone()
        .map(|media| media::start(pool.clone(), media, media::CLEAN_INTERVAL));

    let counting = activity::start(pool.clone(), activity::CHECK_INTERVAL);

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
    let state = AppState::new(
        pool.clone(),
        Keys {
            registry: config.registry_keys.clone(),
            operator: config.operator_keys.clone(),
        },
    )
    .with_levels(config.registry_levels.clone())
    .with_media(media)
    .with_limiter(Limiter::new(
        config.limits.clone(),
        config.trusted_proxies.clone(),
    ));
    let result = serve(listener, state, shutdown_signal(), config.shutdown_grace).await;
    maintenance.abort();
    counting.abort();
    if let Some(cleaning) = cleaning {
        cleaning.abort();
    }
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

/// Las imágenes se guardan en `dir` y las descodifica otro proceso de este mismo binario.
async fn media_store(dir: &Path) -> std::io::Result<Media> {
    media::check_dir(dir).await?;
    Ok(Media::new(dir.to_owned(), std::env::current_exe()?))
}

fn fail(err: &DbError, message: &'static str) -> ExitCode {
    tracing::error!(code = err.code, error = %err.detail, "{message}");
    ExitCode::FAILURE
}
