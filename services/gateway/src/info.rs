//! `GET /v1/info` (`docs/06` §6): versión de protocolo, llaves del registro, límites y
//! versión de catálogo.

use axum::Json;
use axum::extract::State;
use serde::Serialize;
use social_core::{MAX_EVENT_BYTES, MAX_TAGS, PROTOCOL_VERSION};

use crate::state::AppState;

/// Respuesta de `GET /v1/info`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Info {
    /// Versión de esta pasarela.
    pub gateway_version: &'static str,
    /// Versiones de protocolo que la pasarela acepta.
    pub protocol_versions: Vec<i64>,
    /// Llaves públicas vigentes del registro, en hexadecimal (`SOCIAL_REGISTRY_KEYS`).
    pub registry_keys: Vec<String>,
    /// Límites de los eventos.
    pub limits: Limits,
    /// Versión del catálogo de zonas. Ausente hasta F1-T06.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub catalog_version: Option<String>,
}

/// Límites que comprueba el núcleo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Limits {
    /// Tamaño máximo de un evento serializado, en bytes.
    pub max_event_bytes: usize,
    /// Número máximo de etiquetas.
    pub max_tags: usize,
}

impl Info {
    /// Información de esta compilación con las llaves del registro configuradas.
    pub fn current(registry_keys: &[[u8; 32]]) -> Self {
        Self {
            gateway_version: env!("CARGO_PKG_VERSION"),
            protocol_versions: vec![PROTOCOL_VERSION],
            registry_keys: registry_keys.iter().map(hex::encode).collect(),
            limits: Limits {
                max_event_bytes: MAX_EVENT_BYTES,
                max_tags: MAX_TAGS,
            },
            catalog_version: None,
        }
    }
}

/// Manejador de `GET /v1/info`.
pub async fn get_info(State(state): State<AppState>) -> Json<Info> {
    Json(Info::current(&state.keys.registry))
}
