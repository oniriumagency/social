//! Pasarela de Social (`docs/06` §6, F1-T01 a F1-T03, F1-T08 a F1-T10, F1-T12, F1-T14, F1-T15 y F1-T17).
//!
//! Configuración por entorno, errores con los códigos del núcleo, trazas que redactan por
//! tipo, `GET /v1/info`, cierre ordenado, la base de datos con sus migraciones y las
//! particiones mensuales del feed por zona, la ingesta de eventos (`POST /v1/events`), su
//! lectura, las conversaciones, el feed por zona con la gente activa de cada una, las cuentas
//! con sus perfiles y seguidos, las imágenes, la moderación, los límites de frecuencia y la descripción OpenAPI.

pub mod about;
pub mod account;
pub mod activity;
pub mod auth;
pub mod config;
pub mod db;
pub mod error;
pub mod event;
pub mod feed;
pub mod info;
pub mod ingest;
pub mod levels;
pub mod limits;
pub mod media;
pub mod moderation;
pub mod openapi;
pub mod partitions;
pub mod proofs;
pub mod redact;
pub mod server;
pub mod state;
pub mod store;
pub mod telemetry;
pub mod thread;
pub mod zones;

pub use config::{Config, ConfigError, LogFormat};
pub use db::{DbConfig, DbError};
pub use error::{ApiCode, ApiError};
pub use server::{app, serve, serve_router};
pub use state::{AppState, Keys};
