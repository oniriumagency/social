//! Lo que ve un operador para moderar (`docs/10` §3, F1-T15, ADR-060): los reportes sin atender
//! y las acciones que valen ahora. Actuar es publicar un `mod.action`, como cualquier evento.
//!
//! Un operador tiene su propia cuenta, sin nivel y separada de la personal. Nada de esto dice
//! quién reportó.

use std::collections::BTreeMap;

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use crate::auth;
use crate::db::DbError;
use crate::error::{ApiCode, ApiError, ErrorBody};
use crate::feed::{Cursor, MAX_PAGE_BYTES, PageQuery, Row, cut_with, text};
use crate::state::AppState;
use crate::store;

/// Cosas reportadas que se dan de una vez. Al atenderlas salen las siguientes.
pub const MAX_ITEMS: i64 = 50;
/// Notas que se dan de cada una, las más nuevas.
const MAX_NOTES: i64 = 20;

/// Lo reportado que espera a un operador.
#[derive(Debug, Serialize, ToSchema)]
pub struct Reports {
    /// Lo que más personas han reportado primero y, si empatan, lo que más lleva esperando.
    pub items: Vec<Reported>,
    /// Cuántas cosas esperan en total.
    pub waiting: i64,
}

/// Una publicación o una cuenta reportada.
#[derive(Debug, Serialize, ToSchema)]
pub struct Reported {
    /// La publicación o la cuenta, en hexadecimal.
    pub target: String,
    /// Si es una publicación, su evento como texto con sus bytes exactos.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub post: Option<String>,
    /// El `account.profile` de su autor, o de la cuenta reportada. Ausente si no tiene.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub profile: Option<String>,
    /// Cuántas cuentas distintas la han reportado.
    pub people: i64,
    /// Cuántas por cada motivo.
    pub reasons: BTreeMap<String, i64>,
    /// Lo que escribieron las más recientes, hasta 20.
    pub notes: Vec<String>,
    /// Cuándo llegó el reporte más viejo, en segundos Unix.
    pub since: i64,
}

/// Una página de acciones que valen ahora.
#[derive(Debug, Serialize, ToSchema)]
pub struct ModerationPage {
    /// De la más nueva a la más vieja.
    pub actions: Vec<InForce>,
    /// Con qué pedir la página siguiente. Ausente si no hay más.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub next: Option<String>,
}

/// Algo oculto, suspendido o bloqueado, que se puede deshacer.
#[derive(Debug, Serialize, ToSchema)]
pub struct InForce {
    /// El `mod.action`, como texto con sus bytes exactos.
    pub action: String,
    /// La publicación oculta. Ausente si es una cuenta o una imagen.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub post: Option<String>,
}

/// Lo reportado sin atender. Solo para operadores.
#[utoipa::path(
    get,
    path = "/v1/moderation/reports",
    params(
        ("Authorization" = String, Header,
         description = "Social <auth.request de un operador con purpose read_reports>, firmado hace menos de 60 s")
    ),
    responses(
        (status = 200, description = "Lo que espera", body = Reports),
        (status = 400, description = "El permiso no es válido", body = ErrorBody),
        (status = 401, description = "Falta el permiso, o no es de un operador", body = ErrorBody),
        (status = 500, description = "Fallo interno", body = ErrorBody),
    )
)]
pub async fn get_reports(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Reports>, ApiError> {
    auth::operator(&state, &headers, auth::READ_REPORTS).await?;
    reports(&state.pool).await.map(Json).map_err(|e| failed(&e))
}

/// Lo oculto, suspendido y bloqueado ahora. Solo para operadores.
#[utoipa::path(
    get,
    path = "/v1/moderation/actions",
    params(
        PageQuery,
        ("Authorization" = String, Header,
         description = "Social <auth.request de un operador con purpose read_moderation>, firmado hace menos de 60 s")
    ),
    responses(
        (status = 200, description = "Una página", body = ModerationPage),
        (status = 400, description = "La petición no se entiende", body = ErrorBody),
        (status = 401, description = "Falta el permiso, o no es de un operador", body = ErrorBody),
        (status = 500, description = "Fallo interno", body = ErrorBody),
    )
)]
pub async fn get_actions(
    State(state): State<AppState>,
    headers: HeaderMap,
    query: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<ModerationPage>, ApiError> {
    auth::operator(&state, &headers, auth::READ_MODERATION).await?;
    let (after, limit) = PageQuery::read(query)?;
    actions(&state.pool, after, limit, (state.clock)())
        .await
        .map(Json)
        .map_err(|e| failed(&e))
}

/// Descarta los reportes sobre una publicación o una cuenta: se borran sin hacer nada más.
/// Repetirlo no hace nada. Solo para operadores.
#[utoipa::path(
    delete,
    path = "/v1/moderation/reports/{target}",
    params(
        ("target" = String, Path, description = "La publicación o la cuenta, en hexadecimal"),
        ("Authorization" = String, Header,
         description = "Social <auth.request de la llave principal de un operador con purpose dismiss_reports y target en nonce>, firmado hace menos de 60 s")
    ),
    responses(
        (status = 204, description = "Descartados"),
        (status = 400, description = "El permiso no es válido", body = ErrorBody),
        (status = 401, description = "Falta el permiso, no es de un operador o es para otra cosa", body = ErrorBody),
        (status = 404, description = "No es un identificador", body = ErrorBody),
        (status = 500, description = "Fallo interno", body = ErrorBody),
    )
)]
pub async fn dismiss_reports(
    State(state): State<AppState>,
    Path(target): Path<String>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let allowed = auth::operator_root(&state, &headers, auth::DISMISS_REPORTS).await?;
    let mut key = [0; 32];
    hex::decode_to_slice(&target, &mut key)
        .map_err(|_| ApiError::new(ApiCode::NotFound, "target not found"))?;
    if auth::nonce(&allowed) != Some(key) {
        return Err(auth::invalid("el permiso es para otros reportes"));
    }
    let db = |e: sqlx::Error| failed(&DbError::from_sqlx("E_DB", &e));
    let mut tx = state.pool.begin().await.map_err(db)?;
    store::clear_reports(&mut tx, &key)
        .await
        .map_err(|e| failed(&e))?;
    tx.commit().await.map_err(db)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn reports(pool: &PgPool) -> Result<Reports, DbError> {
    let db = |e: sqlx::Error| DbError::from_sqlx("E_DB", &e);
    let waiting = sqlx::query_scalar!(r#"SELECT count(DISTINCT target) AS "n!" FROM reports"#)
        .fetch_one(pool)
        .await
        .map_err(db)?;
    let found = sqlx::query!(
        r#"WITH waiting AS (
             SELECT target, count(*) AS people, min(created_at) AS since
             FROM reports GROUP BY target
             ORDER BY people DESC, since, target LIMIT $1
           )
           SELECT w.target, w.people AS "people!", w.since AS "since!",
                  e.raw AS "post?", a.raw AS "profile?",
                  ARRAY(SELECT r.reason FROM reports r WHERE r.target = w.target) AS "reasons!",
                  ARRAY(SELECT n.raw FROM reports r JOIN events n ON n.id = r.event_id
                        WHERE r.target = w.target
                          AND convert_from(n.raw, 'UTF8')::jsonb -> 'content' ? 'note'
                        ORDER BY r.created_at DESC, r.event_id LIMIT $2) AS "notes!"
           FROM waiting w
             LEFT JOIN events e ON e.id = w.target AND e.kind = 'post.create'
             LEFT JOIN profiles f ON f.account = coalesce(e.account, w.target)
             LEFT JOIN events a ON a.id = f.event_id
           ORDER BY w.people DESC, w.since, w.target"#,
        MAX_ITEMS,
        MAX_NOTES
    )
    .fetch_all(pool)
    .await
    .map_err(db)?;
    let (mut items, mut bytes) = (Vec::new(), 0);
    for row in found {
        let mut reasons = BTreeMap::new();
        for reason in row.reasons {
            *reasons.entry(reason).or_default() += 1;
        }
        let notes: Vec<String> = row.notes.iter().filter_map(|raw| note(raw)).collect();
        bytes += row.post.as_ref().map_or(0, Vec::len)
            + row.profile.as_ref().map_or(0, Vec::len)
            + notes.iter().map(String::len).sum::<usize>();
        // Al menos una, para que la lista nunca se quede parada.
        if bytes > MAX_PAGE_BYTES && !items.is_empty() {
            break;
        }
        items.push(Reported {
            target: hex::encode(row.target),
            post: row.post.map(text).transpose()?,
            profile: row.profile.map(text).transpose()?,
            people: row.people,
            reasons,
            notes,
            since: row.since,
        });
    }
    Ok(Reports { items, waiting })
}

/// La nota de un `report.create`.
fn note(raw: &[u8]) -> Option<String> {
    let event = social_core::Json::parse(raw).ok()?;
    let content = event.as_object()?.get("content")?.as_object()?;
    content.get("note")?.as_str().map(str::to_owned)
}

async fn actions(
    pool: &PgPool,
    after: Cursor,
    limit: u8,
    now: i64,
) -> Result<ModerationPage, DbError> {
    let found = sqlx::query!(
        r#"SELECT m.created_at, m.event_id, a.raw AS "action!", p.raw AS "post?"
           FROM moderation m JOIN events a ON a.id = m.event_id
             LEFT JOIN events p ON p.id = m.target AND m.action = 'hide'
           WHERE m.action <> 'restore' AND (m.until IS NULL OR m.until > $4)
             AND (m.created_at, m.event_id) < ($1, $2)
           ORDER BY m.created_at DESC, m.event_id DESC LIMIT $3"#,
        after.created_at,
        &after.id[..],
        i64::from(limit) + 1,
        now
    )
    .fetch_all(pool)
    .await
    .map_err(|e| DbError::from_sqlx("E_DB", &e))?;
    let mut posts = BTreeMap::new();
    let rows = found
        .into_iter()
        .map(|found| {
            let extra = found.post.as_ref().map_or(0, Vec::len);
            if let Some(post) = found.post {
                posts.insert(found.event_id.clone(), post);
            }
            let row = Row {
                created_at: found.created_at,
                post_id: found.event_id,
                raw: found.action,
            };
            (row, extra)
        })
        .collect();
    let (rows, next) = cut_with(rows, limit, MAX_PAGE_BYTES)?;
    let actions = rows
        .into_iter()
        .map(|row| {
            Ok(InForce {
                post: posts.remove(&row.post_id).map(text).transpose()?,
                action: text(row.raw)?,
            })
        })
        .collect::<Result<_, DbError>>()?;
    Ok(ModerationPage { actions, next })
}

fn failed(err: &DbError) -> ApiError {
    tracing::error!(code = err.code, error = %err.detail, "moderation lookup failed");
    ApiError::internal()
}
