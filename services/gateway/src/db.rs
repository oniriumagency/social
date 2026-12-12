//! Base de datos de la pasarela (`docs/06` §9, F1-T02).
//!
//! Conexión a PostgreSQL, migraciones embebidas en el binario y comprobación de que el
//! esquema de la base de datos es el que el binario espera. Las consultas usan las macros
//! de `sqlx`, que las verifican en compilación contra el esquema (`.sqlx/`).

use std::fmt;
use std::time::Duration;

use sqlx::PgPool;
use sqlx::migrate::{Migrate, MigrateError, Migrator};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};

use crate::redact::Secret;

/// URL de conexión a PostgreSQL (`DATABASE_URL`). Es la variable que usan también las
/// macros y las pruebas de `sqlx`.
pub const ENV_DATABASE_URL: &str = "DATABASE_URL";
/// Conexiones máximas del grupo (`SOCIAL_DB_MAX_CONNECTIONS`).
pub const ENV_DB_MAX_CONNECTIONS: &str = "SOCIAL_DB_MAX_CONNECTIONS";

const DEFAULT_MAX_CONNECTIONS: u32 = 10;
const MAX_MAX_CONNECTIONS: u32 = 200;
const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(5);

/// Migraciones de `services/gateway/migrations`, embebidas al compilar.
pub static MIGRATOR: Migrator = sqlx::migrate!();

/// Configuración de la base de datos.
#[derive(Debug)]
pub struct DbConfig {
    /// URL de conexión. Lleva la contraseña: nunca se registra.
    pub url: Secret<String>,
    /// Conexiones máximas del grupo.
    pub max_connections: u32,
}

/// Error de la base de datos, con un código estable y sin datos de conexión.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DbError {
    /// Código estable: `E_CONFIG`, `E_DB_CONNECT`, `E_DB_SCHEMA` o `E_DB`.
    pub code: &'static str,
    /// Qué falló, sin valores de configuración ni contraseñas.
    pub detail: String,
}

impl DbError {
    fn config(var: &'static str, expected: &'static str) -> Self {
        Self {
            code: "E_CONFIG",
            detail: format!("{var} debe ser {expected}"),
        }
    }

    fn schema(detail: impl Into<String>) -> Self {
        Self {
            code: "E_DB_SCHEMA",
            detail: detail.into(),
        }
    }

    /// Error de `sqlx` en una operación de la base de datos.
    pub fn from_sqlx(code: &'static str, err: &sqlx::Error) -> Self {
        Self {
            code,
            detail: describe(err),
        }
    }
}

impl fmt::Display for DbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for DbError {}

/// Describe un error de `sqlx` sin copiar su mensaje completo, que podría incluir partes
/// de la URL de conexión. De la base de datos solo se toma el código SQLSTATE.
pub fn describe(err: &sqlx::Error) -> String {
    match err {
        sqlx::Error::Configuration(_) => "configuración de conexión inválida".to_owned(),
        sqlx::Error::Io(io) => format!("error de red ({:?})", io.kind()),
        sqlx::Error::Tls(_) => "error de TLS".to_owned(),
        sqlx::Error::Protocol(_) => "error de protocolo".to_owned(),
        sqlx::Error::PoolTimedOut => "tiempo agotado esperando una conexión".to_owned(),
        sqlx::Error::PoolClosed => "grupo de conexiones cerrado".to_owned(),
        sqlx::Error::Database(db) => match db.code() {
            Some(code) => format!("error de la base de datos (SQLSTATE {code})"),
            None => "error de la base de datos".to_owned(),
        },
        _ => "error de la base de datos".to_owned(),
    }
}

impl DbConfig {
    /// Lee la configuración del entorno del proceso.
    pub fn from_env() -> Result<Self, DbError> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    /// Lee la configuración con una función de consulta (para pruebas).
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, DbError> {
        let get = |name: &str| lookup(name).filter(|v| !v.trim().is_empty());

        let url = get(ENV_DATABASE_URL).ok_or_else(|| {
            DbError::config(
                ENV_DATABASE_URL,
                "la URL de PostgreSQL (postgres://usuario:contraseña@host:puerto/base)",
            )
        })?;
        let url = url.trim().to_owned();
        let valid_scheme = url.starts_with("postgres://") || url.starts_with("postgresql://");
        if !valid_scheme || url.parse::<PgConnectOptions>().is_err() {
            return Err(DbError::config(
                ENV_DATABASE_URL,
                "una URL de PostgreSQL válida (postgres://...)",
            ));
        }

        let max_connections = match get(ENV_DB_MAX_CONNECTIONS) {
            None => DEFAULT_MAX_CONNECTIONS,
            Some(v) => v
                .trim()
                .parse::<u32>()
                .ok()
                .filter(|n| (1..=MAX_MAX_CONNECTIONS).contains(n))
                .ok_or_else(|| {
                    DbError::config(ENV_DB_MAX_CONNECTIONS, "un número entero entre 1 y 200")
                })?,
        };

        Ok(Self {
            url: Secret::new(url),
            max_connections,
        })
    }

    /// Abre el grupo de conexiones y comprueba que la base de datos responde.
    pub async fn connect(&self) -> Result<PgPool, DbError> {
        let options = self
            .url
            .expose()
            .parse::<PgConnectOptions>()
            .map_err(|e| DbError::from_sqlx("E_CONFIG", &e))?;
        PgPoolOptions::new()
            .max_connections(self.max_connections)
            .acquire_timeout(ACQUIRE_TIMEOUT)
            .connect_with(options)
            .await
            .map_err(|e| DbError::from_sqlx("E_DB_CONNECT", &e))
    }
}

/// Aplica las migraciones pendientes (`pnpm db:migrate`).
pub async fn migrate(pool: &PgPool) -> Result<(), DbError> {
    MIGRATOR.run(pool).await.map_err(|e| match e {
        MigrateError::Execute(err) => DbError::from_sqlx("E_DB_SCHEMA", &err),
        other => DbError::schema(migrate_error(&other)),
    })
}

/// Comprueba, sin cambiar nada, que todas las migraciones del binario están aplicadas y
/// sin modificar. La pasarela no arranca si falta alguna: se aplican con `pnpm db:migrate`.
///
/// Una migración aplicada que el binario no conoce se acepta, porque las migraciones son
/// compatibles hacia atrás (`docs/11`) y un binario anterior puede convivir con ellas.
pub async fn check_schema(pool: &PgPool) -> Result<(), DbError> {
    let has_table =
        sqlx::query_scalar!(r#"SELECT to_regclass('_sqlx_migrations') IS NOT NULL AS "exists!""#)
            .fetch_one(pool)
            .await
            .map_err(|e| DbError::from_sqlx("E_DB", &e))?;
    if !has_table {
        return Err(DbError::schema(
            "la base de datos no tiene migraciones; ejecuta «pnpm db:migrate»",
        ));
    }

    let mut conn = pool
        .acquire()
        .await
        .map_err(|e| DbError::from_sqlx("E_DB_CONNECT", &e))?;
    if let Some(version) = conn
        .dirty_version(&MIGRATOR.table_name)
        .await
        .map_err(|e| DbError::schema(migrate_error(&e)))?
    {
        return Err(DbError::schema(format!(
            "la migración {version} quedó a medias"
        )));
    }
    let applied = conn
        .list_applied_migrations(&MIGRATOR.table_name)
        .await
        .map_err(|e| DbError::schema(migrate_error(&e)))?;

    for migration in MIGRATOR
        .iter()
        .filter(|m| !m.migration_type.is_down_migration())
    {
        match applied.iter().find(|a| a.version == migration.version) {
            None => {
                return Err(DbError::schema(format!(
                    "falta la migración {}; ejecuta «pnpm db:migrate»",
                    migration.version
                )));
            }
            Some(a) if a.checksum != migration.checksum => {
                return Err(DbError::schema(format!(
                    "la migración {} aplicada no coincide con la del binario",
                    migration.version
                )));
            }
            Some(_) => {}
        }
    }
    Ok(())
}

fn migrate_error(err: &MigrateError) -> String {
    match err {
        MigrateError::Execute(e) => describe(e),
        MigrateError::VersionMismatch(v) => {
            format!("la migración {v} aplicada no coincide con la del binario")
        }
        MigrateError::VersionMissing(v) => {
            format!("la migración {v} está aplicada pero el binario no la conoce")
        }
        MigrateError::Dirty(v) => format!("la migración {v} quedó a medias"),
        _ => "error de migración".to_owned(),
    }
}
