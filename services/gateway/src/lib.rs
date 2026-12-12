//! Pasarela de Social (`docs/06` §6, F1-T01 y F1-T02).
//!
//! Configuración por entorno, errores con los códigos del núcleo, trazas que redactan por
//! tipo, `GET /v1/info`, cierre ordenado, y la base de datos con sus migraciones y las
//! particiones mensuales del feed por zona.

pub mod config;
pub mod db;
pub mod error;
pub mod info;
pub mod partitions;
pub mod redact;
pub mod server;
pub mod telemetry;

pub use config::{Config, ConfigError, LogFormat};
pub use db::{DbConfig, DbError};
pub use error::{ApiCode, ApiError};
pub use server::{app, serve, serve_router};
