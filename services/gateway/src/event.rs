//! `GET /v1/events/{id}` (`docs/06` §6): un evento, con los bytes exactos que se recibieron
//! para que el cliente compruebe la firma.

use axum::extract::{Path, State};
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};

use crate::error::{ApiCode, ApiError, ErrorBody};
use crate::state::AppState;
use crate::store;

/// Un evento con su firma.
#[utoipa::path(
    get,
    path = "/v1/events/{id}",
    params(("id" = String, Path, description = "Identificador, en hexadecimal")),
    responses(
        (
            status = 200,
            description = "El evento, según spec/schemas/envelope.schema.json",
            body = Object,
            content_type = "application/json"
        ),
        (status = 404, description = "No está, o se borró", body = ErrorBody),
        (status = 500, description = "Fallo interno", body = ErrorBody),
    )
)]
pub async fn get_event(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    // Un identificador mal escrito no es de ningún evento.
    let mut key = [0; 32];
    let raw = match hex::decode_to_slice(&id, &mut key) {
        Ok(()) => store::event(&state.pool, &key).await.map_err(|err| {
            tracing::error!(code = err.code, error = %err.detail, "event lookup failed");
            ApiError::internal()
        })?,
        Err(_) => None,
    };
    let raw = raw.ok_or_else(|| ApiError::new(ApiCode::NotFound, "event not found"))?;
    Ok(([(CONTENT_TYPE, "application/json")], raw).into_response())
}
