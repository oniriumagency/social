//! `POST /v1/events` (`docs/06` §3 y §6, F1-T03): ingesta de un evento firmado.
//!
//! Orden: lee el cuerpo con el límite de tamaño; valida con la validación universal del
//! núcleo (pasos 1 a 6 y límites del tipo), primero solo con las llaves y, si falta
//! estado, otra vez contra el estado de la base; aplica el paso 7
//! (reloj); rechaza los tipos efímeros; guarda los bytes exactos, una sola vez por `id`,
//! pone las publicaciones en los feeds de su zona, anota los permisos de dispositivo, las
//! republicaciones, los perfiles, los «me gusta», los seguidos y los reportes, borra y modera.
//! Antes de guardar aplica los límites de frecuencia de la cuenta (paso 8).

use axum::Json;
use axum::body::{Body, to_bytes};
use axum::extract::State;
use axum::http::StatusCode;
use serde::Serialize;
use social_core::vectors::MemoryContext;
use social_core::{Attestation, ErrorCode, Event, MAX_EVENT_BYTES, validate_event};
use utoipa::ToSchema;

use crate::error::{ApiCode, ApiError, ErrorBody};
use crate::levels;
use crate::limits::Action;
use crate::state::AppState;
use crate::store::{self, Lookup, Stored};

/// Diferencia máxima entre `created_at` y el reloj del servidor (paso 7).
pub const MAX_CLOCK_SKEW_SECS: i64 = 600;
/// Tipos válidos que la pasarela no guarda ni reenvía (`docs/06` §4).
pub const EPHEMERAL_KINDS: &[&str] = &["auth.request"];

/// Respuesta de una ingesta correcta.
#[derive(Debug, Serialize, ToSchema)]
pub struct Accepted {
    /// Identificador del evento, en hexadecimal.
    pub id: String,
}

/// Recibe un evento firmado, en sus bytes canónicos. Repetirlo no hace nada.
#[utoipa::path(
    post,
    path = "/v1/events",
    request_body(
        content = Object,
        content_type = "application/json",
        description = "El evento, según spec/schemas/envelope.schema.json"
    ),
    responses(
        (status = 201, description = "Es nuevo", body = Accepted),
        (status = 200, description = "Ya estaba, o hay uno más nuevo que lo reemplaza", body = Accepted),
        (status = 400, description = "No es válido", body = ErrorBody),
        (status = 403, description = "Borra algo de otra cuenta, usa una imagen bloqueada o la cuenta está suspendida", body = ErrorBody),
        (status = 413, description = "Es demasiado grande", body = ErrorBody),
        (status = 429, description = "Demasiadas veces; `Retry-After` dice cuánto esperar", body = ErrorBody),
        (status = 500, description = "Fallo interno", body = ErrorBody),
        (status = 503, description = "No se pudo consultar el nivel; vale reintentar", body = ErrorBody),
    )
)]
pub async fn post_event(
    State(state): State<AppState>,
    body: Body,
) -> Result<(StatusCode, Json<Accepted>), ApiError> {
    // Paso 1 antes de leer de más: un byte por encima del límite basta para rechazar.
    let bytes = to_bytes(body, MAX_EVENT_BYTES + 1)
        .await
        .map_err(read_error)?;

    let (event, level) = validate(&state, &bytes).await?;
    // Paso 7: solo en la ingesta.
    check_clock(&state, &event, MAX_CLOCK_SKEW_SECS)?;
    if EPHEMERAL_KINDS.contains(&event.kind()) {
        return Err(ApiError::new(
            ApiCode::KindNotAccepted,
            "este tipo no se guarda ni se reenvía",
        ));
    }

    // Paso 8. Se cuenta antes de guardar: así dos a la vez no pasan del tope.
    let now = (state.clock)();
    // Lo que firma el registro no gasta el cupo de la cuenta.
    let by_registry = state.keys.registry.contains(event.signer());
    let action = Action::of(event.kind()).filter(|_| !by_registry);
    if let Some(action) = action
        && let Err(err) = state.limiter.take(event.account(), action, level, now)
    {
        // Repetir lo que ya está guardado sigue sin hacer nada, tampoco fallar.
        let known = store::known(&state.pool, event.id()).await;
        return if known.map_err(|err| internal(&err))? {
            Ok((StatusCode::OK, accepted(&event)))
        } else {
            Err(err)
        };
    }
    let stored = store::insert_event(&state.pool, &event, &bytes, level)
        .await
        .map_err(|err| internal(&err))?;
    if let Some(action) = action
        && stored != Stored::New
    {
        state.limiter.give_back(event.account(), action, now);
    }

    let status = match stored {
        Stored::New => StatusCode::CREATED,
        Stored::Known => StatusCode::OK,
        Stored::ZoneUnknown => {
            return Err(ApiError::new(
                ApiCode::ZoneUnknown,
                "la zona no está en el catálogo de esta pasarela",
            ));
        }
        Stored::MediaMissing => {
            return Err(ApiError::new(
                ApiCode::MediaMissing,
                "hay una imagen que no se ha subido",
            ));
        }
        Stored::TargetUnknown => {
            return Err(ApiError::new(
                ApiCode::TargetUnknown,
                "la publicación a la que se refiere no está o se borró",
            ));
        }
        Stored::RootMismatch => {
            return Err(ApiError::new(
                ApiCode::RootMismatch,
                "root no es el principio de esa conversación",
            ));
        }
        Stored::FollowLimit => {
            return Err(ApiError::new(
                ApiCode::FollowLimit,
                format!(
                    "se pueden seguir {} cuentas como mucho",
                    store::MAX_FOLLOWED
                ),
            ));
        }
        Stored::Suspended => return Err(suspended()),
        Stored::MediaBlocked => {
            return Err(ApiError::new(
                ApiCode::MediaBlocked,
                "hay una imagen bloqueada por moderación",
            ));
        }
        Stored::NotAuthor => {
            return Err(ApiError::new(
                ApiCode::NotAuthor,
                "solo se borra lo de la propia cuenta",
            ));
        }
    };
    Ok((status, accepted(&event)))
}

fn accepted(event: &Event) -> Json<Accepted> {
    Json(Accepted {
        id: hex::encode(event.id()),
    })
}

/// Validación universal (pasos 1 a 6 y límites del tipo) contra el estado de la base y de la
/// lista. Da también el nivel de la cuenta, si hizo falta consultarlo.
pub(crate) async fn validate(
    state: &AppState,
    bytes: &[u8],
) -> Result<(Event, Option<u8>), ApiError> {
    // Primera pasada sin estado de la base, solo con las llaves: rechaza sin consultar la
    // base todo lo que falla en los pasos 1 a 4 (esquema, id, firma). Si solo le falta
    // estado (delegación o nivel), se carga el de ese evento y se valida de nuevo.
    // Más estado nunca convierte en válido un evento que ya falló por otra razón.
    let keys_only = store::context(&state.pool, &state.keys, None)
        .await
        .map_err(|err| internal(&err))?;
    match validate_event(bytes, &keys_only) {
        Ok(event) => Ok((event, None)),
        Err(err) if needs_state(err.code) => {
            let lookup = Lookup::from_bytes(bytes);
            let mut ctx = store::context(&state.pool, &state.keys, lookup)
                .await
                .map_err(|err| internal(&err))?;
            let known = add_level(state, lookup, &mut ctx).await;
            let event = validate_event(bytes, &ctx).map_err(|err| match err.code {
                // Sin la lista no se sabe si de verdad le falta nivel.
                ErrorCode::AttestationMissing | ErrorCode::LevelInsufficient if !known => {
                    ApiError::new(
                        ApiCode::LevelUnavailable,
                        "no se pudo consultar el nivel de la cuenta",
                    )
                }
                _ => err.into(),
            })?;
            // Defensa: el estado cargado es el de este evento.
            if lookup
                != Some(Lookup {
                    account: *event.account(),
                    signer: *event.signer(),
                    created_at: event.created_at(),
                })
            {
                tracing::error!(
                    code = "E_INTERNAL",
                    "ingest lookup does not match the validated event"
                );
                return Err(ApiError::internal());
            }
            let level = ctx
                .attestations
                .get(event.account())
                .and_then(|known| known.first())
                .map(|known| known.level);
            Ok((event, level))
        }
        Err(err) => Err(err.into()),
    }
}

/// El evento se firmó hace poco según el reloj del servidor.
pub(crate) fn check_clock(state: &AppState, event: &Event, max_secs: i64) -> Result<(), ApiError> {
    if (event.created_at() - (state.clock)()).abs() > max_secs {
        return Err(ApiError::new(
            ApiCode::ClockSkew,
            format!("created_at está a más de {max_secs} segundos del reloj del servidor"),
        ));
    }
    Ok(())
}

/// Pone en el contexto el nivel que da la lista pública. Falso si no se pudo consultar, o si
/// la pasarela no está conectada a ninguna.
async fn add_level(state: &AppState, lookup: Option<Lookup>, ctx: &mut MemoryContext) -> bool {
    let Some(l) = lookup else {
        return true;
    };
    let Some(file) = &state.levels else {
        return false;
    };
    match levels::level(file, &l.account, l.created_at).await {
        Ok(level) => {
            // La lista contesta para ese instante, no por un plazo.
            let level = level.map(|level| Attestation {
                level,
                valid_from: l.created_at,
                expires_at: l.created_at.saturating_add(1),
            });
            ctx.attestations.insert(l.account, Vec::from_iter(level));
            true
        }
        Err(err) => {
            tracing::error!(
                code = "E_LEVEL_UNAVAILABLE",
                error = %err.kind(),
                "cannot ask the public list for a level"
            );
            false
        }
    }
}

/// El rechazo de lo que intenta una cuenta suspendida.
pub(crate) fn suspended() -> ApiError {
    ApiError::new(
        ApiCode::AccountSuspended,
        "la cuenta está suspendida por moderación",
    )
}

fn internal(err: &crate::DbError) -> ApiError {
    tracing::error!(code = err.code, error = %err.detail, "ingest storage failed");
    ApiError::internal()
}

/// Códigos de los pasos 5 y 6, que dependen de la base y de la lista.
const fn needs_state(code: ErrorCode) -> bool {
    matches!(
        code,
        ErrorCode::DelegationMissing
            | ErrorCode::DelegationRevoked
            | ErrorCode::DelegationExpired
            | ErrorCode::DelegationScope
            | ErrorCode::AttestationMissing
            | ErrorCode::LevelInsufficient
    )
}

/// Error al leer el cuerpo: el límite de tamaño es `E_EVENT_TOO_LARGE` (413); un cuerpo
/// cortado o ilegible es `E_JSON_INVALID` (400).
fn read_error(err: axum::Error) -> ApiError {
    if err.into_inner().is::<http_body_util::LengthLimitError>() {
        ApiError::new(
            ApiCode::Core(ErrorCode::EventTooLarge),
            format!("el máximo es {MAX_EVENT_BYTES} bytes"),
        )
    } else {
        ApiError::new(
            ApiCode::Core(ErrorCode::JsonInvalid),
            "no se pudo leer el cuerpo completo",
        )
    }
}
