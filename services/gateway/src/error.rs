//! Errores de la API con códigos estables (`docs/06` §6).
//!
//! Los errores de validación de eventos usan los códigos del núcleo (`ErrorCode`). La
//! pasarela solo añade los códigos de transporte que el núcleo no cubre.

use std::fmt;

use axum::Json;
use axum::http::StatusCode;
use axum::http::header::RETRY_AFTER;
use axum::response::{IntoResponse, Response};
use serde_json::json;
use social_core::{CoreError, ErrorCode};
use social_media::MediaError;
use utoipa::openapi::schema::{ObjectBuilder, Type};
use utoipa::openapi::{RefOr, Schema};
use utoipa::{PartialSchema, ToSchema};

/// Código de error de la API.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiCode {
    /// Error de validación del núcleo.
    Core(ErrorCode),
    /// La ruta no existe.
    NotFound,
    /// La ruta existe, pero no con ese método.
    MethodNotAllowed,
    /// Fallo interno. El detalle va a las trazas, nunca a la respuesta.
    Internal,
    /// `created_at` a más de 10 minutos del reloj del servidor (paso 7, solo en la ingesta).
    ClockSkew,
    /// Tipo válido que no se guarda ni se reenvía (`auth.request`).
    KindNotAccepted,
    /// No se pudo consultar el nivel de la cuenta. Vale reintentar con el mismo evento.
    LevelUnavailable,
    /// La zona de la publicación no está en el catálogo.
    ZoneUnknown,
    /// Los parámetros de una consulta no se entienden.
    QueryInvalid,
    /// Una imagen que no vale.
    Media(MediaError),
    /// El `cid` no es el del archivo que llegó.
    MediaMismatch,
    /// La publicación usa una imagen que no se ha subido, o que ya se borró.
    MediaMissing,
    /// Esta pasarela no guarda imágenes.
    MediaUnavailable,
    /// Hay demasiadas subidas a la vez, o esta tardó demasiado. Vale reintentar.
    MediaBusy,
    /// Falta el `auth.request`, o no es para esta petición.
    AuthInvalid,
    /// Responde, republica o borra algo que no está o que ya se borró.
    TargetUnknown,
    /// La respuesta cita como raíz otra conversación.
    RootMismatch,
    /// Solo el autor borra lo suyo.
    NotAuthor,
    /// La cuenta ya sigue a todas las que puede.
    FollowLimit,
    /// La cuenta está suspendida: no puede publicar, reaccionar ni cambiar su perfil.
    AccountSuspended,
    /// La imagen está bloqueada por moderación.
    MediaBlocked,
    /// Demasiadas veces en poco tiempo. `Retry-After` dice cuántos segundos esperar.
    RateLimited,
}

impl ApiCode {
    /// Códigos propios de la pasarela, además de los del núcleo.
    pub const GATEWAY: &'static [Self] = &[
        Self::NotFound,
        Self::MethodNotAllowed,
        Self::Internal,
        Self::ClockSkew,
        Self::KindNotAccepted,
        Self::LevelUnavailable,
        Self::ZoneUnknown,
        Self::QueryInvalid,
        Self::Media(MediaError::Format),
        Self::Media(MediaError::Corrupt),
        Self::Media(MediaError::TooLarge),
        Self::Media(MediaError::Dimensions),
        Self::Media(MediaError::Metadata),
        Self::MediaMismatch,
        Self::MediaMissing,
        Self::MediaUnavailable,
        Self::MediaBusy,
        Self::AuthInvalid,
        Self::TargetUnknown,
        Self::RootMismatch,
        Self::NotAuthor,
        Self::FollowLimit,
        Self::AccountSuspended,
        Self::MediaBlocked,
        Self::RateLimited,
    ];

    /// Código estable en el cable.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Core(code) => code.as_str(),
            Self::NotFound => "E_NOT_FOUND",
            Self::MethodNotAllowed => "E_METHOD_NOT_ALLOWED",
            Self::Internal => "E_INTERNAL",
            Self::ClockSkew => "E_CLOCK_SKEW",
            Self::KindNotAccepted => "E_KIND_NOT_ACCEPTED",
            Self::LevelUnavailable => "E_LEVEL_UNAVAILABLE",
            Self::ZoneUnknown => "E_ZONE_UNKNOWN",
            Self::QueryInvalid => "E_QUERY_INVALID",
            Self::Media(err) => err.code(),
            Self::MediaMismatch => "E_MEDIA_MISMATCH",
            Self::MediaMissing => "E_MEDIA_MISSING",
            Self::MediaUnavailable => "E_MEDIA_UNAVAILABLE",
            Self::MediaBusy => "E_MEDIA_BUSY",
            Self::AuthInvalid => "E_AUTH_INVALID",
            Self::TargetUnknown => "E_TARGET_UNKNOWN",
            Self::RootMismatch => "E_ROOT_MISMATCH",
            Self::NotAuthor => "E_NOT_AUTHOR",
            Self::FollowLimit => "E_FOLLOW_LIMIT",
            Self::AccountSuspended => "E_ACCOUNT_SUSPENDED",
            Self::MediaBlocked => "E_MEDIA_BLOCKED",
            Self::RateLimited => "E_RATE_LIMITED",
        }
    }

    /// Estado HTTP que acompaña al código.
    pub const fn status(self) -> StatusCode {
        match self {
            Self::Core(ErrorCode::EventTooLarge) | Self::Media(MediaError::TooLarge) => {
                StatusCode::PAYLOAD_TOO_LARGE
            }
            Self::Core(_) => StatusCode::BAD_REQUEST,
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::MethodNotAllowed => StatusCode::METHOD_NOT_ALLOWED,
            Self::Internal => StatusCode::INTERNAL_SERVER_ERROR,
            Self::ClockSkew
            | Self::KindNotAccepted
            | Self::ZoneUnknown
            | Self::QueryInvalid
            | Self::Media(_)
            | Self::MediaMismatch
            | Self::MediaMissing
            | Self::TargetUnknown
            | Self::RootMismatch
            | Self::FollowLimit => StatusCode::BAD_REQUEST,
            Self::NotAuthor | Self::AccountSuspended | Self::MediaBlocked => StatusCode::FORBIDDEN,
            Self::RateLimited => StatusCode::TOO_MANY_REQUESTS,
            Self::AuthInvalid => StatusCode::UNAUTHORIZED,
            Self::LevelUnavailable | Self::MediaUnavailable | Self::MediaBusy => {
                StatusCode::SERVICE_UNAVAILABLE
            }
        }
    }
}

impl fmt::Display for ApiCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Los códigos, como lista cerrada en la OpenAPI: los del núcleo y los de la pasarela.
impl PartialSchema for ApiCode {
    fn schema() -> RefOr<Schema> {
        let core = ErrorCode::ALL.iter().map(|&code| Self::Core(code));
        let codes = core.chain(Self::GATEWAY.iter().copied());
        ObjectBuilder::new()
            .schema_type(Type::String)
            .description(Some("Código estable (docs/06 §6)."))
            .enum_values(Some(codes.map(Self::as_str)))
            .into()
    }
}

impl ToSchema for ApiCode {
    fn name() -> std::borrow::Cow<'static, str> {
        "ErrorCode".into()
    }
}

/// Cuerpo de toda respuesta de error. Solo describe la API: lo escribe [`ApiError`].
#[derive(Debug, ToSchema)]
pub struct ErrorBody {
    /// El error.
    pub error: ErrorDetail,
}

/// Detalle de un error.
#[derive(Debug, ToSchema)]
pub struct ErrorDetail {
    /// Código estable.
    pub code: ApiCode,
    /// Mensaje para desarrolladores. No se muestra a la persona.
    pub message: String,
}

/// Error que la pasarela devuelve al cliente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiError {
    /// Código estable.
    pub code: ApiCode,
    /// Mensaje para desarrolladores. Nunca lleva secretos ni datos personales.
    pub message: String,
    /// Segundos que hay que esperar, si se sabe.
    pub retry_after: Option<i64>,
}

impl ApiError {
    /// Crea un error con su mensaje.
    pub fn new(code: ApiCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            retry_after: None,
        }
    }

    /// Ruta inexistente.
    pub fn not_found() -> Self {
        Self::new(ApiCode::NotFound, "route not found")
    }

    /// Método no admitido en la ruta.
    pub fn method_not_allowed() -> Self {
        Self::new(ApiCode::MethodNotAllowed, "method not allowed")
    }

    /// Demasiadas veces: cabe otra dentro de `secs` segundos.
    pub fn rate_limited(secs: i64) -> Self {
        Self {
            retry_after: Some(secs),
            ..Self::new(ApiCode::RateLimited, "demasiadas veces en poco tiempo")
        }
    }

    /// Fallo interno, sin detalle.
    pub fn internal() -> Self {
        Self::new(ApiCode::Internal, "internal error")
    }
}

impl From<CoreError> for ApiError {
    fn from(err: CoreError) -> Self {
        // El detalle del núcleo solo nombra campos (ver `CoreError`).
        Self::new(ApiCode::Core(err.code), err.detail)
    }
}

impl From<MediaError> for ApiError {
    fn from(err: MediaError) -> Self {
        Self::new(ApiCode::Media(err), "la imagen no se puede publicar")
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = json!({ "error": { "code": self.code.as_str(), "message": self.message } });
        let mut response = (self.code.status(), Json(body)).into_response();
        if let Some(secs) = self.retry_after {
            response.headers_mut().insert(RETRY_AFTER, secs.into());
        }
        response
    }
}
