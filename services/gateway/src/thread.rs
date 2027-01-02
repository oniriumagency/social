//! `GET /v1/events/{id}/thread` (`docs/06` §6, F1-T09): la conversación de una publicación.
//!
//! Se entrega entera, de la más vieja a la más nueva, y no solo lo que cuelga de la pedida: si
//! se borra una respuesta intermedia, las que la seguían no se pierden.

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Path, Query, State};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::{IntoParams, ToSchema};

use crate::about::{PostInfo, about};
use crate::db::DbError;
use crate::error::{ApiCode, ApiError, ErrorBody};
use crate::feed::{Cursor, DEFAULT_LIMIT, MAX_LIMIT, MAX_PAGE_BYTES, Row, cut, text};
use crate::proofs::{Proofs, proofs};
use crate::state::AppState;

/// Cuántas publicaciones anteriores a la pedida se dan como mucho, además de la primera.
pub const MAX_ANCESTORS: i32 = 6;
/// Tamaño de lo que explica los huecos de una página como mucho.
const MAX_DELETED_BYTES: usize = 64 * 1024;
/// Lo que puede ocupar el camino: la pedida, sus anteriores y la primera.
const MAX_PATH_BYTES: usize = (MAX_ANCESTORS as usize + 2) * social_core::MAX_EVENT_BYTES;

/// Lo que se pide.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ThreadQuery {
    /// `next` de la página anterior. Sin él, empieza por la respuesta más vieja.
    cursor: Option<String>,
    /// Respuestas por página, de 1 a 50. Por omisión, 30.
    #[param(minimum = 1, maximum = 50)]
    limit: Option<u8>,
}

/// Una página de una conversación. Cada evento va como texto con sus bytes exactos.
#[derive(Debug, Serialize, ToSchema)]
pub struct ThreadPage {
    /// El camino hasta la publicación pedida, ella incluida: la primera de la conversación y las
    /// 6 más cercanas. Vacío en las páginas siguientes. Lo borrado, lo oculto y lo retirado no están.
    pub path: Vec<String>,
    /// Todas las respuestas de la conversación, de la más vieja a la más nueva.
    pub replies: Vec<String>,
    /// Los `post.delete` de lo que falta en esta página: la pedida, la primera o aquello a lo
    /// que alguien responde. Demuestran que lo borró su autor.
    pub deleted: Vec<String>,
    /// Los `mod.action` de lo que falta en esos mismos sitios porque se ocultó o se retiró, con
    /// su motivo.
    pub moderated: Vec<String>,
    /// Nivel y contadores de las publicaciones de `path` y `replies`.
    pub posts: Vec<PostInfo>,
    /// Los `account.profile` de sus autores. Puede faltar alguno: no tiene, o no cabía.
    pub authors: Vec<String>,
    /// Con qué comprobar quién firma `path`, `replies`, `deleted` y `authors`, y con qué nivel.
    pub proofs: Proofs,
    /// Con qué pedir la página siguiente. Ausente si no hay más.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub next: Option<String>,
}

/// La conversación de una publicación.
#[utoipa::path(
    get,
    path = "/v1/events/{id}/thread",
    params(
        ("id" = String, Path, description = "Una publicación cualquiera de la conversación"),
        ThreadQuery
    ),
    responses(
        (status = 200, description = "Una página", body = ThreadPage),
        (status = 400, description = "La petición no se entiende", body = ErrorBody),
        (status = 404, description = "No es de ninguna publicación", body = ErrorBody),
        (status = 500, description = "Fallo interno", body = ErrorBody),
        (status = 503, description = "No se pudo consultar el nivel; vale reintentar", body = ErrorBody),
    )
)]
pub async fn get_thread(
    State(state): State<AppState>,
    Path(id): Path<String>,
    query: Result<Query<ThreadQuery>, QueryRejection>,
) -> Result<Json<ThreadPage>, ApiError> {
    let invalid = |what| ApiError::new(ApiCode::QueryInvalid, what);
    let missing = || ApiError::new(ApiCode::NotFound, "post not found");
    let Query(query) = query.map_err(|_| invalid("limit es un número"))?;
    let limit = query.limit.unwrap_or(DEFAULT_LIMIT);
    if !(1..=MAX_LIMIT).contains(&limit) {
        return Err(invalid("limit va de 1 a 50"));
    }
    let after = match &query.cursor {
        None => None,
        Some(text) => {
            Some(Cursor::decode(text).ok_or_else(|| invalid("cursor no es de una página"))?)
        }
    };
    let mut key = [0; 32];
    hex::decode_to_slice(&id, &mut key).map_err(|_| missing())?;
    let (mut page, ids) = page(&state.pool, &key, after, limit)
        .await
        .map_err(|err| {
            tracing::error!(code = err.code, error = %err.detail, "thread lookup failed");
            ApiError::internal()
        })?
        .ok_or_else(missing)?;
    page.proofs = proofs(&state, &ids).await?;
    Ok(Json(page))
}

/// Una página, todavía sin comprobantes, y los eventos que lleva. `None` si `id` no es de una
/// publicación.
async fn page(
    pool: &PgPool,
    id: &[u8; 32],
    after: Option<Cursor>,
    limit: u8,
) -> Result<Option<(ThreadPage, Vec<Vec<u8>>)>, DbError> {
    let db = |e: sqlx::Error| DbError::from_sqlx("E_DB", &e);
    // De una respuesta borrada ya no se sabe en qué conversación estaba: se da su lápida. Si lo
    // borrado era la primera, sus respuestas siguen aquí.
    let Some(root) = sqlx::query_scalar!(
        r#"SELECT coalesce(p.root, e.id) AS "root!"
           FROM events e LEFT JOIN posts p ON p.id = e.id
           WHERE e.id = $1 AND e.kind = 'post.create'"#,
        &id[..]
    )
    .fetch_optional(pool)
    .await
    .map_err(db)?
    else {
        return Ok(None);
    };

    let path = if after.is_some() {
        Vec::new()
    } else {
        sqlx::query_as!(
            Row,
            r#"WITH RECURSIVE up AS (
                 SELECT id, reply_to, 0 AS steps FROM posts WHERE id = $1
                 UNION ALL
                 SELECT p.id, p.reply_to, up.steps + 1 FROM up JOIN posts p ON p.id = up.reply_to
                 WHERE up.steps < $3
               ), path AS (
                 SELECT id, steps FROM up
                 UNION ALL
                 SELECT $2, $3 + 1 WHERE NOT EXISTS (SELECT 1 FROM up WHERE id = $2)
               )
               SELECT e.created_at, e.id AS post_id, e.raw AS "raw!"
               FROM path JOIN events e ON e.id = path.id
               WHERE e.deleted_at IS NULL
                 AND NOT EXISTS (SELECT 1 FROM moderation m
                                 WHERE m.target = e.id AND m.action = 'hide')
               ORDER BY path.steps DESC"#,
            &id[..],
            &root,
            MAX_ANCESTORS
        )
        .fetch_all(pool)
        .await
        .map_err(db)?
    };

    let after = after.unwrap_or(Cursor {
        created_at: -1,
        id: [0; 32],
    });
    // Se pide una de más para saber si hay otra página.
    let rows = sqlx::query_as!(
        Row,
        r#"SELECT p.created_at, p.id AS post_id, e.raw AS "raw!"
           FROM posts p JOIN events e ON e.id = p.id
           WHERE p.root = $1 AND (p.created_at, p.id) > ($2, $3) AND e.deleted_at IS NULL
             AND NOT EXISTS (SELECT 1 FROM moderation m
                             WHERE m.target = p.id AND m.action = 'hide')
           ORDER BY p.created_at, p.id
           LIMIT $4"#,
        &root,
        after.created_at,
        &after.id[..],
        i64::from(limit) + 1
    )
    .fetch_all(pool)
    .await
    .map_err(db)?;
    // El camino también cuenta: entre los dos no pasan del tamaño de una página.
    let taken: usize = path.iter().map(|row| row.raw.len()).sum();
    let (replies, next) = cut(rows, limit, MAX_PAGE_BYTES - taken.min(MAX_PATH_BYTES))?;

    let shown: Vec<Vec<u8>> = path
        .iter()
        .chain(&replies)
        .map(|r| r.post_id.clone())
        .collect();
    let asked = [id.to_vec(), root];
    let gaps = sqlx::query!(
        r#"SELECT d.id, d.kind, d.raw AS "raw!"
           FROM events e LEFT JOIN moderation m ON m.target = e.id AND m.action = 'hide'
             JOIN events d ON d.id = coalesce(e.deleted_by, m.event_id)
           WHERE e.id IN (SELECT unnest($1::bytea[])
                          UNION SELECT reply_to FROM posts WHERE id = ANY($2))
           ORDER BY d.created_at, d.id"#,
        &asked,
        &shown
    )
    .fetch_all(pool)
    .await
    .map_err(db)?;

    let (posts, authors) = about(pool, &shown).await?;
    let mut bytes = 0;
    let gaps = gaps.into_iter().take_while(|gap| {
        bytes += gap.raw.len();
        bytes <= MAX_DELETED_BYTES
    });
    let mut signed = shown;
    let (mut deleted, mut moderated) = (Vec::new(), Vec::new());
    for gap in gaps {
        let list = if gap.kind == "mod.action" {
            &mut moderated
        } else {
            signed.push(gap.id);
            &mut deleted
        };
        list.push(text(gap.raw)?);
    }

    let texts = |rows: Vec<Row>| -> Result<Vec<_>, DbError> {
        rows.into_iter().map(|row| text(row.raw)).collect()
    };
    let page = ThreadPage {
        path: texts(path)?,
        replies: texts(replies)?,
        deleted,
        moderated,
        posts,
        authors,
        proofs: Proofs::default(),
        next,
    };
    Ok(Some((page, signed)))
}

// Con el camino más largo todavía cabe una respuesta: si no, la conversación se quedaría parada.
const _: () = assert!(MAX_PATH_BYTES + social_core::MAX_EVENT_BYTES <= MAX_PAGE_BYTES);
