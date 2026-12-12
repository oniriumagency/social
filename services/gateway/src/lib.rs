//! Pasarela de Social (`docs/06` §6, F1-T01).
//!
//! Esqueleto: configuración por entorno, errores con los códigos del núcleo, trazas que
//! redactan por tipo, `GET /v1/info` y cierre ordenado.

pub mod config;
pub mod error;
pub mod info;
pub mod redact;
pub mod server;
pub mod telemetry;

pub use config::{Config, ConfigError, LogFormat};
pub use error::{ApiCode, ApiError};
pub use server::{app, serve, serve_router};
