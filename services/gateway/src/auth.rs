//! Permiso de una petición (`docs/06` §4 y §7): un `auth.request` firmado por un dispositivo,
//! o por la llave principal donde se actúa,
//! en la cabecera `Authorization: Social <evento>`.

use axum::http::HeaderMap;
use axum::http::header::AUTHORIZATION;
use social_core::{Event, Json};

use crate::error::{ApiCode, ApiError};
use crate::ingest;
use crate::state::AppState;

/// Lo que puede tardar una petición desde que se firma (`docs/06` §4).
const MAX_AGE_SECS: i64 = 60;

/// `purpose` de cada lectura que solo ve su dueño. Uno por ruta: el permiso de una no abre otra.
pub const READ_FOLLOWING: &str = "read_following";
pub const READ_FOLLOWING_FEED: &str = "read_following_feed";
pub const READ_MINE: &str = "read_mine";
/// Lo mismo, de las rutas de moderación.
pub const READ_REPORTS: &str = "read_reports";
pub const READ_MODERATION: &str = "read_moderation";
pub const DISMISS_REPORTS: &str = "dismiss_reports";

/// El `auth.request` de la cabecera, si es válido, reciente y para `purpose`, y el nivel de su
/// cuenta.
pub(crate) async fn permission(
    state: &AppState,
    headers: &HeaderMap,
    purpose: &str,
) -> Result<(Event, Option<u8>), ApiError> {
    let event = headers
        .get(AUTHORIZATION)
        .and_then(|value| value.as_bytes().strip_prefix(b"Social "))
        .ok_or_else(|| invalid("falta el permiso"))?;
    let (event, level) = ingest::validate(state, event).await?;
    let asked = event.content().get("purpose").and_then(Json::as_str);
    if event.kind() != "auth.request" || asked != Some(purpose) {
        return Err(invalid("el permiso no es para esto"));
    }
    ingest::check_clock(state, &event, MAX_AGE_SECS)?;
    Ok((event, level))
}

/// La cuenta que pide leer lo suyo.
pub(crate) async fn owner(
    state: &AppState,
    headers: &HeaderMap,
    purpose: &str,
) -> Result<[u8; 32], ApiError> {
    let (event, _) = permission(state, headers, purpose).await?;
    Ok(*event.account())
}

/// El permiso de un operador: su cuenta es una de las llaves configuradas.
pub(crate) async fn operator(
    state: &AppState,
    headers: &HeaderMap,
    purpose: &str,
) -> Result<Event, ApiError> {
    let (event, _) = permission(state, headers, purpose).await?;
    if !state.keys.operator.contains(event.account()) {
        return Err(invalid("esa cuenta no modera"));
    }
    Ok(event)
}

/// Lo mismo, pero firmado con la llave principal: actuar no le basta a un dispositivo (ADR-062).
pub(crate) async fn operator_root(
    state: &AppState,
    headers: &HeaderMap,
    purpose: &str,
) -> Result<Event, ApiError> {
    let event = operator(state, headers, purpose).await?;
    if event.signer() != event.account() {
        return Err(invalid("esto lo firma la llave principal"));
    }
    Ok(event)
}

/// El `nonce` del permiso, en los que dicen ahí para qué archivo o qué reportes son.
pub(crate) fn nonce(event: &Event) -> Option<[u8; 32]> {
    let mut nonce = [0; 32];
    let text = event.content().get("nonce").and_then(Json::as_str)?;
    hex::decode_to_slice(text, &mut nonce).ok()?;
    Some(nonce)
}

pub(crate) fn invalid(detail: &'static str) -> ApiError {
    ApiError::new(ApiCode::AuthInvalid, detail)
}
