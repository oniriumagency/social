//! `GET /v1/feed` (`docs/06` §6, F1-T08): las publicaciones de una zona de cualquier nivel, de
//! la más nueva a la más vieja.

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::{IntoParams, ToSchema};

use crate::db::DbError;
use crate::error::{ApiCode, ApiError, ErrorBody};
use crate::state::AppState;

/// Publicaciones por página si no se pide otra cosa.
pub const DEFAULT_LIMIT: u8 = 30;
/// Publicaciones por página como mucho.
pub const MAX_LIMIT: u8 = 50;
/// Una página se corta antes de pasar de aquí, sin contar el escape de JSON, que como mucho la
/// duplica. Así unas publicaciones enormes no hacen que el cliente rechace la respuesta.
pub const MAX_PAGE_BYTES: usize = 256 * 1024;

/// Una posición en una lista de publicaciones: la de la última entregada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cursor {
    pub(crate) created_at: i64,
    pub(crate) id: [u8; 32],
}

impl Cursor {
    /// Delante de la publicación más nueva.
    const START: Self = Self {
        created_at: i64::MAX,
        id: [0xff; 32],
    };

    fn encode(self) -> String {
        hex::encode([&self.created_at.to_be_bytes()[..], &self.id].concat())
    }

    pub(crate) fn decode(text: &str) -> Option<Self> {
        let mut bytes = [0; 40];
        hex::decode_to_slice(text, &mut bytes).ok()?;
        let (created_at, id) = bytes.split_at(8);
        Some(Self {
            created_at: i64::from_be_bytes(created_at.try_into().ok()?),
            id: id.try_into().ok()?,
        })
    }
}

/// Una publicación leída de la base.
pub(crate) struct Row {
    pub(crate) created_at: i64,
    pub(crate) post_id: Vec<u8>,
    pub(crate) raw: Vec<u8>,
}

/// Las que caben en una página, como texto, y el cursor de la siguiente si quedan más.
/// En `rows` viene una de más que `limit` si la hay.
pub(crate) fn cut(mut rows: Vec<Row>, limit: u8) -> Result<(Vec<Row>, Option<String>), DbError> {
    let mut bytes = 0;
    let fits = rows
        .iter()
        .take(usize::from(limit))
        .take_while(|row| {
            bytes += row.raw.len();
            bytes <= MAX_PAGE_BYTES
        })
        .count();
    let more = rows.len() > fits;
    rows.truncate(fits);
    let next = match rows.last() {
        Some(last) if more => Some(
            Cursor {
                created_at: last.created_at,
                id: last.post_id[..].try_into().map_err(|_| unreadable())?,
            }
            .encode(),
        ),
        _ => None,
    };
    Ok((rows, next))
}

/// Los bytes exactos de un evento, como texto.
pub(crate) fn text(raw: Vec<u8>) -> Result<String, DbError> {
    String::from_utf8(raw).map_err(|_| unreadable())
}

fn unreadable() -> DbError {
    DbError {
        code: "E_DB",
        detail: "un evento guardado no se puede leer".to_owned(),
    }
}

/// Lo que se pide.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct FeedQuery {
    /// Zona, de cualquier nivel.
    zone: String,
    /// `next` de la página anterior. Sin él, empieza por lo más nuevo.
    cursor: Option<String>,
    /// Publicaciones por página, de 1 a 50. Por omisión, 30.
    #[param(minimum = 1, maximum = 50)]
    limit: Option<u8>,
}

/// Una página de publicaciones.
#[derive(Debug, Serialize, ToSchema)]
pub struct FeedPage {
    /// Cada evento, como texto con sus bytes exactos, para poder comprobar la firma.
    pub events: Vec<String>,
    /// Con qué pedir la página siguiente. Ausente si no hay más.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub next: Option<String>,
}

/// Publicaciones de una zona, de la más nueva a la más vieja, sin las respuestas.
#[utoipa::path(
    get,
    path = "/v1/feed",
    params(FeedQuery),
    responses(
        (status = 200, description = "Una página", body = FeedPage),
        (status = 400, description = "La petición no se entiende", body = ErrorBody),
        (status = 404, description = "La zona no está en el catálogo", body = ErrorBody),
        (status = 500, description = "Fallo interno", body = ErrorBody),
    )
)]
pub async fn get_feed(
    State(state): State<AppState>,
    query: Result<Query<FeedQuery>, QueryRejection>,
) -> Result<Json<FeedPage>, ApiError> {
    let invalid = |what| ApiError::new(ApiCode::QueryInvalid, what);
    // El motivo del rechazo citaría lo que se envió.
    let Query(query) = query.map_err(|_| invalid("zone es obligatoria y limit, un número"))?;
    let limit = query.limit.unwrap_or(DEFAULT_LIMIT);
    if !(1..=MAX_LIMIT).contains(&limit) {
        return Err(invalid("limit va de 1 a 50"));
    }
    let after = match &query.cursor {
        None => Cursor::START,
        Some(text) => Cursor::decode(text).ok_or_else(|| invalid("cursor no es de una página"))?,
    };
    page(&state.pool, &query.zone, after, limit)
        .await
        .map_err(|err| {
            tracing::error!(code = err.code, error = %err.detail, "feed lookup failed");
            ApiError::internal()
        })?
        .map(Json)
        .ok_or_else(|| ApiError::new(ApiCode::NotFound, "zone not found"))
}

/// Una página, o `None` si la zona no existe.
async fn page(
    pool: &PgPool,
    zone: &str,
    after: Cursor,
    limit: u8,
) -> Result<Option<FeedPage>, DbError> {
    let db = |e: sqlx::Error| DbError::from_sqlx("E_DB", &e);
    // `created_at <=` repite parte de la comparación de pares, pero es lo que deja saltarse los
    // meses posteriores al cursor. Se pide una de más para saber si hay otra página.
    let rows = sqlx::query_as!(
        Row,
        r#"SELECT z.created_at, z.post_id, e.raw AS "raw!"
         FROM post_zones z JOIN events e ON e.id = z.post_id
         WHERE z.zone_id = $1 AND z.created_at <= $2 AND (z.created_at, z.post_id) < ($2, $3)
           AND e.deleted_at IS NULL
         ORDER BY z.created_at DESC, z.post_id DESC
         LIMIT $4"#,
        zone,
        after.created_at,
        &after.id[..],
        i64::from(limit) + 1
    )
    .fetch_all(pool)
    .await
    .map_err(db)?;
    if rows.is_empty() {
        let known = sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM zones WHERE id = $1) AS "known!""#,
            zone
        )
        .fetch_one(pool)
        .await
        .map_err(db)?;
        if !known {
            return Ok(None);
        }
    }

    let (rows, next) = cut(rows, limit)?;
    let events = rows
        .into_iter()
        .map(|row| text(row.raw))
        .collect::<Result<_, _>>()?;
    Ok(Some(FeedPage { events, next }))
}

// Un evento cabe siempre en una página: si no, el feed se quedaría parado en él.
const _: () = assert!(social_core::MAX_EVENT_BYTES <= MAX_PAGE_BYTES);
