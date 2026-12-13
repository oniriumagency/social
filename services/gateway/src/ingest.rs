//! `POST /v1/events` (`docs/06` §3 y §6, F1-T03): ingesta de un evento firmado.
//!
//! Orden: lee el cuerpo con el límite de tamaño; valida con la validación universal del
//! núcleo (pasos 1 a 6 y límites del tipo) contra el estado de la base; aplica el paso 7
//! (reloj); rechaza los tipos efímeros; guarda los bytes exactos, una sola vez por `id`.
//! Los límites de frecuencia (paso 8) llegan con F1-T14 y las proyecciones con F1-T04,
//! F1-T05 y F1-T08.

use axum::Json;
use axum::body::{Body, to_bytes};
use axum::extract::State;
use axum::http::StatusCode;
use serde::Serialize;
use social_core::{ErrorCode, MAX_EVENT_BYTES, validate_event};

use crate::error::{ApiCode, ApiError};
use crate::state::AppState;
use crate::store::{self, Lookup};

/// Diferencia máxima entre `created_at` y el reloj del servidor (paso 7).
pub const MAX_CLOCK_SKEW_SECS: i64 = 600;
/// Tipos válidos que la pasarela no guarda ni reenvía (`docs/06` §4).
pub const EPHEMERAL_KINDS: &[&str] = &["auth.request"];

/// Respuesta de una ingesta correcta.
#[derive(Debug, Serialize)]
pub struct Accepted {
    /// Identificador del evento, en hexadecimal.
    pub id: String,
}

/// Manejador de `POST /v1/events`. Responde 201 si el evento es nuevo y 200 si ya estaba.
pub async fn post_event(
    State(state): State<AppState>,
    body: Body,
) -> Result<(StatusCode, Json<Accepted>), ApiError> {
    // Paso 1 antes de leer de más: un byte por encima del límite basta para rechazar.
    let bytes = to_bytes(body, MAX_EVENT_BYTES + 1).await.map_err(|_| {
        ApiError::new(
            ApiCode::Core(ErrorCode::EventTooLarge),
            format!("el máximo es {MAX_EVENT_BYTES} bytes"),
        )
    })?;

    let ctx = store::context(&state.pool, &state.keys, Lookup::from_bytes(&bytes))
        .await
        .map_err(|err| internal(&err))?;
    let event = validate_event(&bytes, &ctx)?;

    // Paso 7: solo en la ingesta.
    let now = (state.clock)();
    if (event.created_at() - now).abs() > MAX_CLOCK_SKEW_SECS {
        return Err(ApiError::new(
            ApiCode::ClockSkew,
            "created_at está a más de 10 minutos del reloj del servidor",
        ));
    }
    if EPHEMERAL_KINDS.contains(&event.kind()) {
        return Err(ApiError::new(
            ApiCode::KindNotAccepted,
            "este tipo no se guarda ni se reenvía",
        ));
    }

    let inserted = store::insert_event(&state.pool, &event, &bytes)
        .await
        .map_err(|err| internal(&err))?;
    let status = if inserted {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    Ok((
        status,
        Json(Accepted {
            id: hex::encode(event.id()),
        }),
    ))
}

fn internal(err: &crate::DbError) -> ApiError {
    tracing::error!(code = err.code, error = %err.detail, "ingest storage failed");
    ApiError::internal()
}
