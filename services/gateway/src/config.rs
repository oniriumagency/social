//! Configuración por variables de entorno.

use std::fmt;
use std::net::SocketAddr;
use std::time::Duration;

/// Dirección de escucha (`SOCIAL_GATEWAY_BIND`). Por defecto, solo local.
pub const ENV_BIND: &str = "SOCIAL_GATEWAY_BIND";
/// Filtro de trazas con la sintaxis de `tracing` (`SOCIAL_LOG`).
pub const ENV_LOG: &str = "SOCIAL_LOG";
/// Formato de las trazas: `text` o `json` (`SOCIAL_LOG_FORMAT`).
pub const ENV_LOG_FORMAT: &str = "SOCIAL_LOG_FORMAT";
/// Segundos que el cierre ordenado espera a las peticiones en curso
/// (`SOCIAL_SHUTDOWN_GRACE_SECS`).
pub const ENV_SHUTDOWN_GRACE: &str = "SOCIAL_SHUTDOWN_GRACE_SECS";

const DEFAULT_BIND: &str = "127.0.0.1:8080";
const DEFAULT_LOG: &str = "info";
const DEFAULT_GRACE_SECS: u64 = 10;
const MAX_GRACE_SECS: u64 = 300;

/// Formato de salida de las trazas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFormat {
    /// Texto legible, para desarrollo.
    Text,
    /// Una línea JSON por evento, para producción.
    Json,
}

/// Configuración de la pasarela.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// Dirección y puerto de escucha.
    pub bind: SocketAddr,
    /// Filtro de trazas.
    pub log_filter: String,
    /// Formato de las trazas.
    pub log_format: LogFormat,
    /// Tiempo máximo de espera del cierre ordenado.
    pub shutdown_grace: Duration,
}

/// Error de configuración, con un código estable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError {
    /// Variable de entorno que falla.
    pub var: &'static str,
    /// Qué se esperaba.
    pub expected: &'static str,
}

impl ConfigError {
    /// Código estable del error.
    pub const CODE: &'static str = "E_CONFIG";
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // No se repite el valor recibido: podría ser un secreto mal colocado.
        write!(f, "{}: {} debe ser {}", Self::CODE, self.var, self.expected)
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    /// Lee la configuración del entorno del proceso.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    /// Lee la configuración con una función de consulta (para pruebas).
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let get = |name: &str| lookup(name).filter(|v| !v.trim().is_empty());

        let bind = get(ENV_BIND)
            .unwrap_or_else(|| DEFAULT_BIND.to_owned())
            .trim()
            .parse::<SocketAddr>()
            .map_err(|_| ConfigError {
                var: ENV_BIND,
                expected: "una dirección IP con puerto, por ejemplo 127.0.0.1:8080",
            })?;

        let log_filter = get(ENV_LOG).unwrap_or_else(|| DEFAULT_LOG.to_owned());
        if tracing_subscriber::EnvFilter::try_new(&log_filter).is_err() {
            return Err(ConfigError {
                var: ENV_LOG,
                expected: "un filtro de trazas válido, por ejemplo «info» o «social_gateway=debug»",
            });
        }

        let log_format = match get(ENV_LOG_FORMAT).as_deref().map(str::trim) {
            None | Some("text") => LogFormat::Text,
            Some("json") => LogFormat::Json,
            Some(_) => {
                return Err(ConfigError {
                    var: ENV_LOG_FORMAT,
                    expected: "«text» o «json»",
                });
            }
        };

        let grace_secs = match get(ENV_SHUTDOWN_GRACE) {
            None => DEFAULT_GRACE_SECS,
            Some(v) => v
                .trim()
                .parse::<u64>()
                .ok()
                .filter(|s| *s <= MAX_GRACE_SECS)
                .ok_or(ConfigError {
                    var: ENV_SHUTDOWN_GRACE,
                    expected: "un número entero de segundos entre 0 y 300",
                })?,
        };

        Ok(Self {
            bind,
            log_filter,
            log_format,
            shutdown_grace: Duration::from_secs(grace_secs),
        })
    }
}
