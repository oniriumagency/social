//! Trazas. Ningún campo lleva la IP ni la ruta completa de la petición: solo el método (los
//! desconocidos, como `OTHER`), la plantilla de la ruta, el estado y la duración
//! (`docs/10` §5). Los valores sensibles se
//! redactan por tipo (`crate::redact`).

use tracing::Subscriber;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::MakeWriter;

use crate::config::{Config, LogFormat};

/// Construye el suscriptor de trazas que escribe en `writer`.
pub fn subscriber<W>(config: &Config, writer: W) -> Box<dyn Subscriber + Send + Sync>
where
    W: for<'a> MakeWriter<'a> + Send + Sync + 'static,
{
    // `Config` ya validó el filtro; si aun así fallara, se usa `info`.
    let filter = EnvFilter::try_new(&config.log_filter).unwrap_or_else(|_| EnvFilter::new("info"));
    let builder = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(writer)
        .with_ansi(false)
        .with_target(false);
    let sub: Box<dyn Subscriber + Send + Sync> = match config.log_format {
        LogFormat::Text => Box::new(builder.finish()),
        LogFormat::Json => Box::new(builder.json().finish()),
    };
    sub
}

/// Instala el suscriptor global, escribiendo en la salida estándar.
pub fn init(config: &Config) {
    // Si ya hay uno instalado (por ejemplo, en pruebas), se respeta.
    let _ = tracing::subscriber::set_global_default(subscriber(config, std::io::stdout));
}
