//! Particiones mensuales de `post_zones` (`docs/06` §9, F1-T02).
//!
//! La tabla se parte por `created_at` en meses UTC. La pasarela crea por adelantado las
//! particiones que hacen falta al arrancar y después cada hora, con la función
//! `ensure_post_zones_partitions` de la migración inicial. Es idempotente y segura con
//! varias pasarelas a la vez.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sqlx::PgPool;

use crate::db::DbError;

/// Meses por delante del actual que se dejan creados. También se asegura el mes anterior.
pub const MONTHS_AHEAD: i32 = 2;
/// Cada cuánto se repite la tarea programada.
pub const MAINTENANCE_INTERVAL: Duration = Duration::from_secs(60 * 60);

/// Asegura las particiones alrededor del instante `at` (segundos Unix). Devuelve cuántas
/// creó.
pub async fn ensure(pool: &PgPool, at: i64) -> Result<i32, DbError> {
    sqlx::query_scalar!(
        r#"SELECT ensure_post_zones_partitions($1, $2) AS "created!""#,
        at,
        MONTHS_AHEAD
    )
    .fetch_one(pool)
    .await
    .map_err(|e| DbError::from_sqlx("E_DB", &e))
}

/// Segundos Unix actuales.
pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// Tarea programada: asegura las particiones cada [`MAINTENANCE_INTERVAL`]. Un fallo se
/// registra y se reintenta en la vuelta siguiente; las particiones ya existen con meses de
/// margen, así que un fallo aislado no corta la ingesta.
pub async fn maintain(pool: PgPool) {
    let mut interval = tokio::time::interval(MAINTENANCE_INTERVAL);
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    // La primera vuelta es inmediata y ya la hizo el arranque.
    interval.tick().await;
    loop {
        interval.tick().await;
        run_once(&pool).await;
    }
}

/// Una vuelta de la tarea programada, con sus trazas.
pub async fn run_once(pool: &PgPool) {
    match ensure(pool, now_unix()).await {
        Ok(0) => tracing::debug!("post_zones partitions up to date"),
        Ok(created) => tracing::info!(created, "post_zones partitions created"),
        Err(err) => {
            tracing::error!(code = err.code, error = %err.detail, "post_zones partition maintenance failed")
        }
    }
}
