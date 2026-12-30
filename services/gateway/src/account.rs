//! Cuentas (`docs/06` §6, F1-T10, ADR-056): su perfil, lo que publican, sus permisos de
//! dispositivo, y lo que solo ve su dueño: a quién sigue y qué le gusta.

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::{IntoParams, ToSchema};

use crate::about::{PostInfo, about};
use crate::auth;
use crate::db::DbError;
use crate::error::{ApiCode, ApiError, ErrorBody};
use crate::feed::{Cursor, MAX_PAGE_BYTES, PageQuery, Row, cut, text};
use crate::levels;
use crate::state::AppState;

/// Publicaciones por las que se puede preguntar a la vez.
pub const MAX_ASKED: usize = 50;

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

/// Las publicaciones por las que se pregunta.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LikesQuery {
    /// Identificadores separados por comas, hasta 50.
    ids: String,
}

/// Qué le gusta a la cuenta que lo pide.
#[derive(Debug, Serialize, ToSchema)]
pub struct Likes {
    /// De las publicaciones pedidas, las que le gustan.
    pub ids: Vec<String>,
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
    let found = sqlx::query!(
        r#"SELECT (SELECT e.raw FROM profiles f JOIN events e ON e.id = f.event_id
                   WHERE f.account = $1) AS profile,
                  (SELECT count(*) FROM follows WHERE followee = $1 AND following) AS "followers!",
                  EXISTS (SELECT 1 FROM events WHERE account = $1) AS "known!""#,
        &account[..]
    )
    .fetch_one(&state.pool)
    .await
    .map_err(|e| failed(&DbError::from_sqlx("E_DB", &e)))?;
    let level = match &state.levels {
        Some(file) => levels::level(file, &account, (state.clock)()).await.ok(),
        None => None,
    }
    // Sin la lista no se sabe si tiene nivel: decir que no lo tiene sería mentir.
    .ok_or_else(|| {
        ApiError::new(
            ApiCode::LevelUnavailable,
            "no se pudo consultar el nivel de la cuenta",
        )
    })?;
    if !found.known && level.is_none() {
        return Err(missing());
    }
    let profile = found.profile.map(text).transpose();
    Ok(Json(Account {
        profile: profile.map_err(|e| failed(&e))?,
        level,
        followers: found.followers,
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
    )
)]
pub async fn get_account_events(
    State(state): State<AppState>,
    Path(account): Path<String>,
    query: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<TimelinePage>, ApiError> {
    let account = key(&account)?;
    let (after, limit) = PageQuery::read(query)?;
    timeline(&state.pool, &[account.to_vec()], after, limit)
        .await
        .map(Json)
        .map_err(|e| failed(&e))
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
         description = "Social <auth.request con purpose read_own>, firmado hace menos de 60 s")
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
    let owner = auth::owner(&state, &headers).await?;
    let (after, limit) = PageQuery::read(query)?;
    let page = async {
        let followed = followed(&state.pool, &owner).await?;
        timeline(&state.pool, &followed, after, limit).await
    };
    page.await.map(Json).map_err(|e| failed(&e))
}

/// A quién sigue quien lo pide. Nadie más puede leerlo.
#[utoipa::path(
    get,
    path = "/v1/following",
    params(
        ("Authorization" = String, Header,
         description = "Social <auth.request con purpose read_own>, firmado hace menos de 60 s")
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
    let owner = auth::owner(&state, &headers).await?;
    let accounts = followed(&state.pool, &owner)
        .await
        .map_err(|e| failed(&e))?;
    Ok(Json(Following {
        accounts: accounts.iter().map(hex::encode).collect(),
    }))
}

/// Cuáles de unas publicaciones le gustan a quien lo pide. Nadie más puede leerlo.
#[utoipa::path(
    get,
    path = "/v1/likes",
    params(
        LikesQuery,
        ("Authorization" = String, Header,
         description = "Social <auth.request con purpose read_own>, firmado hace menos de 60 s")
    ),
    responses(
        (status = 200, description = "Las que le gustan", body = Likes),
        (status = 400, description = "La petición no se entiende", body = ErrorBody),
        (status = 401, description = "Falta el permiso, o no es para esto", body = ErrorBody),
        (status = 500, description = "Fallo interno", body = ErrorBody),
        (status = 503, description = "No se pudo consultar el nivel; vale reintentar", body = ErrorBody),
    )
)]
pub async fn get_likes(
    State(state): State<AppState>,
    headers: HeaderMap,
    query: Result<Query<LikesQuery>, QueryRejection>,
) -> Result<Json<Likes>, ApiError> {
    let owner = auth::owner(&state, &headers).await?;
    let invalid = || ApiError::new(ApiCode::QueryInvalid, "ids son de 1 a 50 identificadores");
    let Query(query) = query.map_err(|_| invalid())?;
    let ids: Vec<Vec<u8>> = query
        .ids
        .split(',')
        .take(MAX_ASKED + 1)
        .map(|id| key(id).map(|id| id.to_vec()).map_err(|_| invalid()))
        .collect::<Result<_, _>>()?;
    if ids.len() > MAX_ASKED {
        return Err(invalid());
    }
    let liked = sqlx::query_scalar!(
        "SELECT target FROM reactions WHERE target = ANY($1) AND account = $2 AND liked
         ORDER BY target",
        &ids,
        &owner[..]
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|e| failed(&DbError::from_sqlx("E_DB", &e)))?;
    Ok(Json(Likes {
        ids: liked.iter().map(hex::encode).collect(),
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

/// Una página de lo que publican `accounts`. Se resuelve al leer (`docs/06` §9).
async fn timeline(
    pool: &PgPool,
    accounts: &[Vec<u8>],
    after: Cursor,
    limit: u8,
) -> Result<TimelinePage, DbError> {
    let db = |e: sqlx::Error| DbError::from_sqlx("E_DB", &e);
    // De cada cuenta, lo más nuevo que pueda entrar en la página; de todo eso, lo más nuevo.
    let found = sqlx::query!(
        r#"WITH newest AS (
             SELECT n.* FROM unnest($1::bytea[]) AS a (account) CROSS JOIN LATERAL (
               (SELECT p.created_at, p.id, NULL::bytea AS target FROM posts p
                WHERE p.account = a.account AND p.root IS NULL AND (p.created_at, p.id) < ($2, $3)
                ORDER BY p.created_at DESC, p.id DESC LIMIT $4)
               UNION ALL
               (SELECT r.created_at, r.id, r.target FROM reposts r
                WHERE r.account = a.account AND r.created_at <= $2 AND (r.created_at, r.id) < ($2, $3)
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
    Ok(TimelinePage {
        events: rows
            .into_iter()
            .map(|r| text(r.raw))
            .collect::<Result<_, _>>()?,
        reposted: reposted.into_values().map(text).collect::<Result<_, _>>()?,
        posts,
        authors,
        next,
    })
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
