//! Configuración por variables de entorno.

use std::fmt;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::time::Duration;

use crate::limits::Limits;

/// Dirección de escucha (`SOCIAL_GATEWAY_BIND`). Por defecto, solo local.
pub const ENV_BIND: &str = "SOCIAL_GATEWAY_BIND";
/// Filtro de trazas con la sintaxis de `tracing` (`SOCIAL_LOG`).
pub const ENV_LOG: &str = "SOCIAL_LOG";
/// Formato de las trazas: `text` o `json` (`SOCIAL_LOG_FORMAT`).
pub const ENV_LOG_FORMAT: &str = "SOCIAL_LOG_FORMAT";
/// Segundos que el cierre ordenado espera a las peticiones en curso
/// (`SOCIAL_SHUTDOWN_GRACE_SECS`).
pub const ENV_SHUTDOWN_GRACE: &str = "SOCIAL_SHUTDOWN_GRACE_SECS";
/// Llaves públicas del registro, en hexadecimal y separadas por comas
/// (`SOCIAL_REGISTRY_KEYS`). Se publican en `/v1/info`.
pub const ENV_REGISTRY_KEYS: &str = "SOCIAL_REGISTRY_KEYS";
/// Llaves públicas de los operadores de moderación (`SOCIAL_OPERATOR_KEYS`).
pub const ENV_OPERATOR_KEYS: &str = "SOCIAL_OPERATOR_KEYS";
/// Archivo privado donde el servicio de la lista pública deja cómo preguntarle
/// (`SOCIAL_REGISTRY_LEVELS`). Vacía, la pasarela no
/// puede saber ningún nivel y pide reintentar (`E_LEVEL_UNAVAILABLE`).
pub const ENV_REGISTRY_LEVELS: &str = "SOCIAL_REGISTRY_LEVELS";
/// Carpeta donde se guardan las imágenes (`SOCIAL_MEDIA_DIR`). Vacía, la pasarela no las
/// acepta (`E_MEDIA_UNAVAILABLE`).
pub const ENV_MEDIA_DIR: &str = "SOCIAL_MEDIA_DIR";
/// Límites de frecuencia que cambian (`SOCIAL_LIMITS`), como `posts_hour=30,reports_day=20`.
/// Los nombres son los campos de [`Limits`].
pub const ENV_LIMITS: &str = "SOCIAL_LIMITS";
/// Direcciones de los intermediarios que ponen `X-Forwarded-For`, separadas por comas
/// (`SOCIAL_TRUSTED_PROXIES`). De cualquier otro, esa cabecera no se cree.
pub const ENV_TRUSTED_PROXIES: &str = "SOCIAL_TRUSTED_PROXIES";
/// Máximo de llaves por lista.
const MAX_KEYS: usize = 16;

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
    /// Llaves públicas del registro (firman `account.presence`).
    pub registry_keys: Vec<[u8; 32]>,
    /// Llaves públicas de los operadores (firman `mod.action`).
    pub operator_keys: Vec<[u8; 32]>,
    /// Archivo del servicio de este equipo que da el nivel de una cuenta.
    pub registry_levels: Option<PathBuf>,
    /// Carpeta de las imágenes.
    pub media_dir: Option<PathBuf>,
    /// Límites de frecuencia.
    pub limits: Limits,
    /// Intermediarios de confianza.
    pub trusted_proxies: Vec<IpAddr>,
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

        let registry_keys = parse_keys(get(ENV_REGISTRY_KEYS), ENV_REGISTRY_KEYS)?;
        let operator_keys = parse_keys(get(ENV_OPERATOR_KEYS), ENV_OPERATOR_KEYS)?;
        let path = |var, expected| {
            get(var)
                .map(|v| {
                    Some(PathBuf::from(v.trim()))
                        .filter(|path| path.is_absolute())
                        .ok_or(ConfigError { var, expected })
                })
                .transpose()
        };
        let registry_levels = path(ENV_REGISTRY_LEVELS, "la ruta completa de un archivo")?;
        let media_dir = path(ENV_MEDIA_DIR, "la ruta completa de una carpeta")?;

        let limits = get(ENV_LIMITS)
            .map_or_else(|| Some(Limits::default()), |v| Limits::parse(&v))
            .ok_or(ConfigError {
                var: ENV_LIMITS,
                expected: "una lista como «posts_hour=30,reports_day=20», con los nombres de docs/06 §8 y números de 1 a 100000",
            })?;
        let trusted_proxies = get(ENV_TRUSTED_PROXIES)
            .map_or_else(
                || Ok(Vec::new()),
                |v| {
                    v.split(',')
                        .map(|ip| ip.trim().parse::<IpAddr>().map(|ip| ip.to_canonical()))
                        .collect()
                },
            )
            .map_err(|_| ConfigError {
                var: ENV_TRUSTED_PROXIES,
                expected: "una lista de direcciones IP separadas por comas",
            })?;

        Ok(Self {
            bind,
            log_filter,
            log_format,
            shutdown_grace: Duration::from_secs(grace_secs),
            registry_keys,
            operator_keys,
            registry_levels,
            media_dir,
            limits,
            trusted_proxies,
        })
    }
}

/// Lista de llaves públicas: 64 caracteres hexadecimales en minúsculas cada una, separadas
/// por comas, sin repetir y como mucho [`MAX_KEYS`]. Ausente o vacía, lista vacía.
fn parse_keys(value: Option<String>, var: &'static str) -> Result<Vec<[u8; 32]>, ConfigError> {
    let err = ConfigError {
        var,
        expected: "una lista de hasta 16 llaves públicas distintas en hexadecimal en minúsculas (64 caracteres), separadas por comas",
    };
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let mut keys: Vec<[u8; 32]> = Vec::new();
    for part in value.split(',') {
        let part = part.trim();
        let valid_hex = part.len() == 64
            && part
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        if !valid_hex {
            return Err(err);
        }
        let mut key = [0u8; 32];
        for (i, byte) in key.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&part[2 * i..2 * i + 2], 16).map_err(|_| err.clone())?;
        }
        if keys.contains(&key) || keys.len() == MAX_KEYS {
            return Err(err);
        }
        keys.push(key);
    }
    Ok(keys)
}
