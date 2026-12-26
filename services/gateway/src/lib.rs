//! Pasarela de Social (`docs/06` §6, F1-T01 a F1-T03).
//!
//! Configuración por entorno, errores con los códigos del núcleo, trazas que redactan por
//! tipo, `GET /v1/info`, cierre ordenado, y la base de datos con sus migraciones y las
//! particiones mensuales del feed por zona, y la ingesta de eventos (`POST /v1/events`).

pub mod config;
pub mod db;
pub mod error;
pub mod info;
pub mod ingest;
pub mod levels;
pub mod partitions;
pub mod redact;
pub mod server;
pub mod state;
pub mod store;
pub mod telemetry;

pub use config::{Config, ConfigError, LogFormat};
pub use db::{DbConfig, DbError};
pub use error::{ApiCode, ApiError};
pub use server::{app, serve, serve_router};
pub use state::{AppState, Keys};
