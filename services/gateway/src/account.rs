//! Cuentas (`docs/06` §6, F1-T10, ADR-056): su perfil, lo que publican, sus permisos de
//! dispositivo, y lo que solo ve su dueño: a quién sigue y qué le gusta.

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use crate::about::{PostInfo, about};
use crate::auth;
use crate::db::DbError;
use crate::error::{ApiCode, ApiError, ErrorBody};
use crate::feed::{Cursor, MAX_PAGE_BYTES, PageQuery, Row, cut, text};
use crate::proofs::{Proofs, proofs, proofs_and_level};
use crate::state::AppState;

/// De lo propio, cuánto se da de cada tipo.
pub const MAX_MINE: i64 = 1000;

/// Lo que se sabe de una cuenta.
#[derive(Debug, Serialize, ToSchema)]
pub struct Account {
    /// Su `account.profile`, como texto con sus bytes exactos. Ausente si no ha escrito ninguno.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub profile: Option<String>,
    /// Su nivel ahora, según la lista pública. Ausente si no tiene.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1, maximum = 3)]
    pub level: Option<u8>,
    /// Cuántas cuentas la siguen. No se dice cuáles.
    pub followers: i64,
    /// El `mod.action` que la suspende, mientras dura: 180 días desde su fecha. Lo que publicó
    /// antes sigue a la vista.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub suspended: Option<String>,
    /// Con qué comprobar quién firma el perfil y el nivel de ahora.
    pub proofs: Proofs,
}

/// Una página de lo que publican unas cuentas, de lo más nuevo a lo más viejo.
#[derive(Debug, Serialize, ToSchema)]
pub struct TimelinePage {
    /// Publicaciones y republicaciones (`post.create` y `post.repost`), cada una como texto con
    /// sus bytes exactos.
    pub events: Vec<String>,
    /// Las publicaciones que citan esas republicaciones.
    pub reposted: Vec<String>,
    /// Nivel y contadores de las publicaciones de las dos listas.
    pub posts: Vec<PostInfo>,
    /// Los `account.profile` de sus autores. Puede faltar alguno: no tiene, o no cabía.
    pub authors: Vec<String>,
    /// Con qué comprobar quién firma todo lo anterior y con qué nivel.
    pub proofs: Proofs,
    /// Con qué pedir la página siguiente. Ausente si no hay más.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub next: Option<String>,
}

/// Una página de permisos de dispositivo.
#[derive(Debug, Serialize, ToSchema)]
pub struct DevicesPage {
    /// Los `device.grant` y `device.revoke` de la cuenta, del más nuevo al más viejo, cada uno
    /// como texto con sus bytes exactos.
    pub events: Vec<String>,
    /// Con qué pedir la página siguiente. Ausente si no hay más.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub next: Option<String>,
}

/// A quién sigue la cuenta que lo pide.
#[derive(Debug, Serialize, ToSchema)]
pub struct Following {
    /// Cuentas, en hexadecimal, de la más reciente a la más antigua.
    pub accounts: Vec<String>,
}

/// Una republicación propia.
#[derive(Debug, Serialize, ToSchema)]
pub struct Reposted {
    /// El `post.repost`: es lo que hay que borrar para deshacerla.
    pub id: String,
    /// La publicación que cita.
    pub target: String,
}

/// Lo que ha hecho la cuenta que lo pide, de lo más nuevo a lo más viejo. Hasta 1000 de cada.
#[derive(Debug, Serialize, ToSchema)]
pub struct Mine {
    /// Publicaciones que le gustan.
    pub likes: Vec<String>,
    /// Sus republicaciones.
    pub reposts: Vec<Reposted>,
}

/// Perfil, nivel y número de seguidores de una cuenta.
#[utoipa::path(
    get,
    path = "/v1/accounts/{account}",
    params(("account" = String, Path, description = "Llave pública raíz, en hexadecimal")),
    responses(
        (status = 200, description = "La cuenta", body = Account),
        (status = 404, description = "No es una cuenta conocida", body = ErrorBody),
        (status = 500, description = "Fallo interno", body = ErrorBody),
        (status = 503, description = "No se pudo consultar el nivel; vale reintentar", body = ErrorBody),
    )
)]
pub async fn get_account(
    State(state): State<AppState>,
    Path(account): Path<String>,
) -> Result<Json<Account>, ApiError> {
    let account = key(&account)?;
    let at = (state.clock)();
    let found = sqlx::query!(
        r#"SELECT (SELECT e.raw FROM profiles f JOIN events e ON e.id = f.event_id
                   WHERE f.account = $1) AS profile,
                  (SELECT event_id FROM profiles WHERE account = $1) AS profile_id,
                  (SELECT count(*) FROM follows WHERE followee = $1 AND following) AS "followers!",
                  (SELECT e.raw FROM moderation m JOIN events e ON e.id = m.event_id
                   WHERE m.target = $1 AND m.action = 'suspend' AND m.until > $2) AS suspended,
                  EXISTS (SELECT 1 FROM events WHERE account = $1) AS "known!""#,
        &account[..],
        at
    )
    .fetch_one(&state.pool)
    .await
    .map_err(|e| failed(&DbError::from_sqlx("E_DB", &e)))?;
    // Sin la lista no se sabe si tiene nivel: decir que no lo tiene sería mentir, y falla.
    let ids: Vec<Vec<u8>> = found.profile_id.into_iter().collect();
    let (proofs, level) = proofs_and_level(&state, &ids, Some((account, at))).await?;
    if !found.known && level.is_none() {
        return Err(missing());
    }
    let profile = found.profile.map(text).transpose();
    let suspended = found.suspended.map(text).transpose();
    Ok(Json(Account {
        profile: profile.map_err(|e| failed(&e))?,
        level,
        followers: found.followers,
        suspended: suspended.map_err(|e| failed(&e))?,
        proofs,
    }))
}

/// Lo que publica y republica una cuenta, sin sus respuestas. Vacío si no hay nada.
#[utoipa::path(
    get,
    path = "/v1/accounts/{account}/events",
    params(
        ("account" = String, Path, description = "Llave pública raíz, en hexadecimal"),
        PageQuery
    ),
    responses(
        (status = 200, description = "Una página", body = TimelinePage),
        (status = 400, description = "La petición no se entiende", body = ErrorBody),
        (status = 404, description = "No es una llave", body = ErrorBody),
        (status = 500, description = "Fallo interno", body = ErrorBody),
        (status = 503, description = "No se pudo consultar el nivel; vale reintentar", body = ErrorBody),
    )
)]
pub async fn get_account_events(
    State(state): State<AppState>,
    Path(account): Path<String>,
    query: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<TimelinePage>, ApiError> {
    let account = key(&account)?;
    let (after, limit) = PageQuery::read(query)?;
    timeline(&state, &[account.to_vec()], after, limit)
        .await
        .map(Json)
}

/// Los permisos de los dispositivos de una cuenta, para comprobar quién firma por ella.
#[utoipa::path(
    get,
    path = "/v1/accounts/{account}/devices",
    params(
        ("account" = String, Path, description = "Llave pública raíz, en hexadecimal"),
        PageQuery
    ),
    responses(
        (status = 200, description = "Una página", body = DevicesPage),
        (status = 400, description = "La petición no se entiende", body = ErrorBody),
        (status = 404, description = "No es una llave", body = ErrorBody),
        (status = 500, description = "Fallo interno", body = ErrorBody),
    )
)]
pub async fn get_account_devices(
    State(state): State<AppState>,
    Path(account): Path<String>,
    query: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<DevicesPage>, ApiError> {
    let account = key(&account)?;
    let (after, limit) = PageQuery::read(query)?;
    let rows = sqlx::query_as!(
        Row,
        r#"SELECT created_at, id AS post_id, raw AS "raw!" FROM events
           WHERE account = $1 AND kind IN ('device.grant', 'device.revoke')
             AND (created_at, id) < ($2, $3)
           ORDER BY created_at DESC, id DESC LIMIT $4"#,
        &account[..],
        after.created_at,
        &after.id[..],
        i64::from(limit) + 1
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|e| failed(&DbError::from_sqlx("E_DB", &e)))?;
    let page = || {
        let (rows, next) = cut(rows, limit, MAX_PAGE_BYTES)?;
        let events = rows.into_iter().map(|r| text(r.raw));
        Ok(DevicesPage {
            events: events.collect::<Result<_, _>>()?,
            next,
        })
    };
    page().map(Json).map_err(|e: DbError| failed(&e))
}

/// Lo que publican y republican las cuentas que sigue quien lo pide.
#[utoipa::path(
    get,
    path = "/v1/feed/following",
    params(
        PageQuery,
        ("Authorization" = String, Header,
         description = "Social <auth.request con purpose read_following_feed>, firmado hace menos de 60 s")
    ),
    responses(
        (status = 200, description = "Una página", body = TimelinePage),
        (status = 400, description = "La petición no se entiende", body = ErrorBody),
        (status = 401, description = "Falta el permiso, o no es para esto", body = ErrorBody),
        (status = 500, description = "Fallo interno", body = ErrorBody),
        (status = 503, description = "No se pudo consultar el nivel; vale reintentar", body = ErrorBody),
    )
)]
pub async fn get_following_feed(
    State(state): State<AppState>,
    headers: HeaderMap,
    query: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<TimelinePage>, ApiError> {
    let owner = auth::owner(&state, &headers, auth::READ_FOLLOWING_FEED).await?;
    let (after, limit) = PageQuery::read(query)?;
    let followed = followed(&state.pool, &owner)
        .await
        .map_err(|e| failed(&e))?;
    timeline(&state, &followed, after, limit).await.map(Json)
}

/// A quién sigue quien lo pide. Nadie más puede leerlo.
#[utoipa::path(
    get,
    path = "/v1/following",
    params(
        ("Authorization" = String, Header,
         description = "Social <auth.request con purpose read_following>, firmado hace menos de 60 s")
    ),
    responses(
        (status = 200, description = "Las cuentas", body = Following),
        (status = 400, description = "El permiso no es válido", body = ErrorBody),
        (status = 401, description = "Falta el permiso, o no es para esto", body = ErrorBody),
        (status = 500, description = "Fallo interno", body = ErrorBody),
        (status = 503, description = "No se pudo consultar el nivel; vale reintentar", body = ErrorBody),
    )
)]
pub async fn get_following(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Following>, ApiError> {
    let owner = auth::owner(&state, &headers, auth::READ_FOLLOWING).await?;
    let accounts = followed(&state.pool, &owner)
        .await
        .map_err(|e| failed(&e))?;
    Ok(Json(Following {
        accounts: accounts.iter().map(hex::encode).collect(),
    }))
}

/// Lo que quien lo pide ha hecho con las publicaciones de otros. Nadie más puede leer lo que le
/// gusta.
///
/// Se da de una vez, sin decir qué publicaciones interesan: preguntar por unas en concreto
/// contaría qué está leyendo la persona.
#[utoipa::path(
    get,
    path = "/v1/mine",
    params(
        ("Authorization" = String, Header,
         description = "Social <auth.request con purpose read_mine>, firmado hace menos de 60 s")
    ),
    responses(
        (status = 200, description = "Lo más reciente", body = Mine),
        (status = 400, description = "El permiso no es válido", body = ErrorBody),
        (status = 401, description = "Falta el permiso, o no es para esto", body = ErrorBody),
        (status = 500, description = "Fallo interno", body = ErrorBody),
        (status = 503, description = "No se pudo consultar el nivel; vale reintentar", body = ErrorBody),
    )
)]
pub async fn get_mine(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Mine>, ApiError> {
    let owner = auth::owner(&state, &headers, auth::READ_MINE).await?;
    let db = |e: sqlx::Error| failed(&DbError::from_sqlx("E_DB", &e));
    // Por los eventos de la cuenta, que tienen índice, y no por las reacciones de todos.
    let liked = sqlx::query_scalar!(
        "SELECT r.target FROM events e JOIN reactions r ON r.event_id = e.id
         WHERE e.account = $1 AND e.kind = 'reaction.set' AND r.liked
         ORDER BY e.created_at DESC, e.id LIMIT $2",
        &owner[..],
        MAX_MINE
    )
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;
    let reposts = sqlx::query!(
        "SELECT id, target FROM reposts WHERE account = $1
         ORDER BY created_at DESC, id LIMIT $2",
        &owner[..],
        MAX_MINE
    )
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;
    Ok(Json(Mine {
        likes: liked.iter().map(hex::encode).collect(),
        reposts: reposts
            .into_iter()
            .map(|r| Reposted {
                id: hex::encode(r.id),
                target: hex::encode(r.target),
            })
            .collect(),
    }))
}

async fn followed(pool: &PgPool, owner: &[u8; 32]) -> Result<Vec<Vec<u8>>, DbError> {
    sqlx::query_scalar!(
        "SELECT followee FROM follows WHERE follower = $1 AND following
         ORDER BY since DESC, followee",
        &owner[..]
    )
    .fetch_all(pool)
    .await
    .map_err(|e| DbError::from_sqlx("E_DB", &e))
}

/// Una página de lo que publican `accounts`, con sus comprobantes.
async fn timeline(
    state: &AppState,
    accounts: &[Vec<u8>],
    after: Cursor,
    limit: u8,
) -> Result<TimelinePage, ApiError> {
    let (mut page, ids) = published(&state.pool, accounts, after, limit)
        .await
        .map_err(|e| failed(&e))?;
    page.proofs = proofs(state, &ids).await?;
    Ok(page)
}

/// Lo que publican `accounts`, todavía sin comprobantes, y los eventos que lleva. Se resuelve al
/// leer (`docs/06` §9).
async fn published(
    pool: &PgPool,
    accounts: &[Vec<u8>],
    after: Cursor,
    limit: u8,
) -> Result<(TimelinePage, Vec<Vec<u8>>), DbError> {
    let db = |e: sqlx::Error| DbError::from_sqlx("E_DB", &e);
    // De cada cuenta, lo más nuevo que pueda entrar en la página; de todo eso, lo más nuevo.
    let found = sqlx::query!(
        r#"WITH newest AS (
             SELECT n.* FROM unnest($1::bytea[]) AS a (account) CROSS JOIN LATERAL (
               (SELECT p.created_at, p.id, NULL::bytea AS target FROM posts p
                WHERE p.account = a.account AND p.root IS NULL AND (p.created_at, p.id) < ($2, $3)
                  AND NOT EXISTS (SELECT 1 FROM moderation m
                                  WHERE m.target = p.id AND m.action = 'hide')
                ORDER BY p.created_at DESC, p.id DESC LIMIT $4)
               UNION ALL
               (SELECT r.created_at, r.id, r.target FROM reposts r
                WHERE r.account = a.account AND r.created_at <= $2 AND (r.created_at, r.id) < ($2, $3)
                  AND NOT EXISTS (SELECT 1 FROM moderation m
                                  WHERE m.target = r.target AND m.action = 'hide')
                ORDER BY r.created_at DESC, r.id DESC LIMIT $4)
             ) n
             ORDER BY n.created_at DESC, n.id DESC LIMIT $4
           )
           SELECT n.created_at AS "created_at!", n.id AS "id!", n.target,
                  e.raw AS "raw!", t.raw AS "reposted?"
           FROM newest n JOIN events e ON e.id = n.id LEFT JOIN events t ON t.id = n.target
           WHERE e.deleted_at IS NULL AND t.deleted_at IS NULL
           ORDER BY n.created_at DESC, n.id DESC"#,
        accounts,
        after.created_at,
        &after.id[..],
        i64::from(limit) + 1
    )
    .fetch_all(pool)
    .await
    .map_err(db)?;
    let mut targets = std::collections::BTreeMap::new();
    let rows = found
        .into_iter()
        .map(|r| {
            let extra = r.reposted.as_ref().map_or(0, Vec::len);
            if let Some((target, raw)) = r.target.zip(r.reposted) {
                targets.insert(r.id.clone(), (target, raw));
            }
            let row = Row {
                created_at: r.created_at,
                post_id: r.id,
                raw: r.raw,
            };
            (row, extra)
        })
        .collect();
    let (rows, next) = crate::feed::cut_with(rows, limit, MAX_PAGE_BYTES)?;
    let mut ids: Vec<Vec<u8>> = rows.iter().map(|r| r.post_id.clone()).collect();
    // La misma publicación republicada por varios se da una vez.
    let reposted: std::collections::BTreeMap<_, _> = rows
        .iter()
        .filter_map(|r| targets.remove(&r.post_id))
        .collect();
    ids.extend(reposted.keys().cloned());
    let (posts, authors) = about(pool, &ids).await?;
    let page = TimelinePage {
        events: rows
            .into_iter()
            .map(|r| text(r.raw))
            .collect::<Result<_, _>>()?,
        reposted: reposted.into_values().map(text).collect::<Result<_, _>>()?,
        posts,
        authors,
        proofs: Proofs::default(),
        next,
    };
    Ok((page, ids))
}

/// Una llave o un identificador en hexadecimal.
fn key(text: &str) -> Result<[u8; 32], ApiError> {
    let mut key = [0; 32];
    hex::decode_to_slice(text, &mut key).map_err(|_| missing())?;
    Ok(key)
}

fn missing() -> ApiError {
    ApiError::new(ApiCode::NotFound, "account not found")
}

fn failed(err: &DbError) -> ApiError {
    tracing::error!(code = err.code, error = %err.detail, "account lookup failed");
    ApiError::internal()
}
