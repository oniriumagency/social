//! Gente activa por zona (`docs/07` R5, ADR-051): se cuenta una vez al día, se publica solo por
//! intervalos y decide en qué zonas se puede publicar sin destacar.

use std::time::Duration;

use axum::Json;
use axum::extract::{Path, State};
use serde::Serialize;
use serde_json::Value;
use sqlx::PgPool;
use tokio::task::JoinHandle;
use utoipa::ToSchema;

use crate::db::DbError;
use crate::error::{ApiCode, ApiError, ErrorBody};
use crate::partitions::now_unix;
use crate::state::AppState;

/// Cuentas activas que hacen falta en una zona para abrir las que tiene dentro.
pub const K: i32 = 30;
/// Último nivel siempre abierto: la ciudad. Tiene tanta gente que nombrarla no delata a nadie.
pub const ALWAYS_OPEN: i16 = 3;
/// Una cuenta cuenta como activa si publicó en este plazo.
pub const WINDOW_SECS: i64 = 30 * 86_400;
/// Cada cuánto se vuelve a contar.
pub const REFRESH_SECS: i64 = 86_400;
/// Cada cuánto se mira si ya toca contar.
pub const CHECK_INTERVAL: Duration = Duration::from_secs(60 * 60);

/// Cuánta gente activa hay, sin la cifra exacta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
pub enum Activity {
    /// Menos de 30 cuentas.
    #[serde(rename = "under_30")]
    Under30,
    /// De 30 a 100.
    #[serde(rename = "from_30_to_100")]
    From30To100,
    /// Más de 100.
    #[serde(rename = "over_100")]
    Over100,
}

impl Activity {
    /// Intervalo de una cifra.
    pub const fn of(accounts: i32) -> Self {
        match accounts {
            ..K => Self::Under30,
            K..=100 => Self::From30To100,
            _ => Self::Over100,
        }
    }
}

/// Cuenta la gente activa si hace un día o más de la última vez. Devuelve si contó.
///
/// Cuentan las cuentas de nivel 2 o más que publicaron o respondieron desde la zona o desde
/// alguna de dentro. No cuentan las que hablan de una zona desde lejos (`remote`).
///
/// # Errors
/// `E_DB` si falla la base de datos.
pub async fn refresh(pool: &PgPool, now: i64) -> Result<bool, DbError> {
    let db = |e: sqlx::Error| DbError::from_sqlx("E_DB", &e);
    let mut tx = pool.begin().await.map_err(db)?;
    // Con varias pasarelas, cuenta una sola.
    let mine = sqlx::query_scalar!(
        r#"SELECT pg_try_advisory_xact_lock(hashtext('zone_stats')) AS "mine!""#
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    let due = sqlx::query_scalar!(
        r#"SELECT coalesce(max(updated_at) <= to_timestamp($1::bigint), true) AS "due!"
           FROM zone_stats"#,
        now - REFRESH_SECS
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    if !mine || !due {
        // Sin esperar, el turno seguiría ocupado un momento más.
        tx.rollback().await.map_err(db)?;
        return Ok(false);
    }
    sqlx::query!(
        "WITH RECURSIVE up AS (
           SELECT id AS leaf, id AS zone, parent_id FROM zones
           UNION
           SELECT up.leaf, z.id, z.parent_id FROM up JOIN zones z ON z.id = up.parent_id
         ), active AS (
           SELECT DISTINCT zone_id, account FROM posts
           WHERE created_at > $1 AND level >= 2 AND zone_mode <> 'remote'
         ), counted AS (
           SELECT up.zone, count(DISTINCT active.account)::integer AS accounts
           FROM active JOIN up ON up.leaf = active.zone_id GROUP BY up.zone
         )
         INSERT INTO zone_stats (zone_id, active_accounts_30d, updated_at)
         SELECT z.id, coalesce(c.accounts, 0), to_timestamp($2::bigint)
         FROM zones z LEFT JOIN counted c ON c.zone = z.id
         ON CONFLICT (zone_id) DO UPDATE SET
           active_accounts_30d = EXCLUDED.active_accounts_30d, updated_at = EXCLUDED.updated_at",
        now - WINDOW_SECS,
        now
    )
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    tx.commit().await.map_err(db)?;
    Ok(true)
}

/// Tarea que cuenta al arrancar, si toca, y vuelve a mirar cada `every`. Si falla, siguen
/// valiendo las cifras anteriores.
pub fn start(pool: PgPool, every: Duration) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(every);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            interval.tick().await;
            match refresh(&pool, now_unix()).await {
                Ok(counted) => tracing::debug!(counted, "zone activity checked"),
                Err(err) => {
                    tracing::error!(code = err.code, error = %err.detail, "zone activity count failed");
                }
            }
        }
    })
}

/// Las zonas en las que se puede publicar.
#[derive(Debug, Serialize, ToSchema)]
pub struct OpenZones {
    /// Identificadores, en orden.
    pub zones: Vec<String>,
}

/// Una zona del catálogo.
#[derive(Debug, Serialize, ToSchema)]
pub struct Zone {
    /// Identificador.
    pub id: String,
    /// De 0 (global) a 5 (barrio).
    pub level: i16,
    /// Nombre en cada idioma.
    #[schema(value_type = std::collections::BTreeMap<String, String>)]
    pub names: Value,
}

/// Una zona, lo que la contiene y su actividad.
#[derive(Debug, Serialize, ToSchema)]
pub struct ZoneDetail {
    /// La zona.
    #[serde(flatten)]
    pub zone: Zone,
    /// Las que la contienen, de la más cercana a la global.
    pub ancestors: Vec<Zone>,
    /// Gente activa en los últimos 30 días.
    pub activity: Activity,
}

/// Todas las zonas abiertas del catálogo vigente de una vez, para que nadie tenga que preguntar por la suya.
#[utoipa::path(
    get,
    path = "/v1/zones/open",
    responses(
        (status = 200, description = "Las zonas abiertas", body = OpenZones),
        (status = 500, description = "Fallo interno", body = ErrorBody),
    )
)]
pub async fn get_open_zones(State(state): State<AppState>) -> Result<Json<OpenZones>, ApiError> {
    let zones = sqlx::query_scalar!(
        "SELECT z.id FROM zones z LEFT JOIN zone_stats parent ON parent.zone_id = z.parent_id
         WHERE z.catalog_version = (SELECT max(catalog_version) FROM zones)
           AND (z.level <= $1 OR parent.active_accounts_30d >= $2)
         ORDER BY z.id",
        ALWAYS_OPEN,
        K
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|e| internal(&e))?;
    Ok(Json(OpenZones { zones }))
}

/// Una zona.
#[utoipa::path(
    get,
    path = "/v1/zones/{id}",
    params(("id" = String, Path, description = "Identificador de la zona")),
    responses(
        (status = 200, description = "La zona", body = ZoneDetail),
        (status = 404, description = "No está en el catálogo", body = ErrorBody),
        (status = 500, description = "Fallo interno", body = ErrorBody),
    )
)]
pub async fn get_zone(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<ZoneDetail>, ApiError> {
    let rows = sqlx::query!(
        r#"WITH RECURSIVE up AS (
             SELECT id, level, parent_id, names FROM zones WHERE id = $1
             UNION
             SELECT z.id, z.level, z.parent_id, z.names FROM zones z JOIN up ON z.id = up.parent_id
           )
           SELECT up.id AS "id!", up.level AS "level!", up.names::text AS "names!",
                  coalesce(s.active_accounts_30d, 0) AS "accounts!"
           FROM up LEFT JOIN zone_stats s ON s.zone_id = up.id ORDER BY up.level DESC"#,
        id
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|e| internal(&e))?;
    let accounts = rows.first().map_or(0, |row| row.accounts);
    let mut path = rows.into_iter().map(|row| {
        let names = serde_json::from_str(&row.names).map_err(|_| ApiError::internal())?;
        Ok(Zone {
            id: row.id,
            level: row.level,
            names,
        })
    });
    let zone = path
        .next()
        .ok_or_else(|| ApiError::new(ApiCode::NotFound, "zone not found"))??;
    Ok(Json(ZoneDetail {
        zone,
        ancestors: path.collect::<Result<_, ApiError>>()?,
        activity: Activity::of(accounts),
    }))
}

fn internal(err: &sqlx::Error) -> ApiError {
    let err = DbError::from_sqlx("E_DB", err);
    tracing::error!(code = err.code, error = %err.detail, "zone lookup failed");
    ApiError::internal()
}
