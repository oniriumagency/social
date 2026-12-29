//! Carga del catálogo de zonas en la tabla `zones` (`docs/07` §2, F1-T06).

use std::path::Path;

use social_zones::{CATALOG_FILE, MANIFEST_FILE, Manifest, ZoneError};
use sqlx::PgPool;

use crate::db::DbError;

/// Resultado de una carga.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Loaded {
    /// Versión del catálogo.
    pub catalog: i32,
    /// Zonas del catálogo.
    pub zones: usize,
}

fn zone_error(err: ZoneError) -> DbError {
    let detail = match err {
        ZoneError::Fingerprint => "el catálogo de zonas no es el que esta versión espera",
        ZoneError::FileMismatch => "la lista de zonas no coincide con su índice",
        // Los de buscar una ubicación no salen al cargar.
        _ => "el catálogo de zonas no se entiende",
    };
    DbError {
        code: err.code(),
        detail: detail.to_owned(),
    }
}

/// Lee el catálogo de una carpeta, comprueba su huella y lo guarda.
///
/// # Errors
/// `E_ZONES_*` si el catálogo falta o no es el esperado; los de [`store`].
pub async fn load(pool: &PgPool, dir: &Path) -> Result<Loaded, DbError> {
    let read = |name: &'static str| {
        let path = dir.join(name);
        async move {
            tokio::fs::read(path).await.map_err(|e| DbError {
                code: "E_ZONES_READ",
                detail: format!("no se puede leer {name} ({})", e.kind()),
            })
        }
    };
    let manifest = Manifest::verify(&read(MANIFEST_FILE).await?).map_err(zone_error)?;
    store(pool, &manifest, &read(CATALOG_FILE).await?).await
}

/// Guarda la lista de zonas, ya con un índice comprobado. Repetirla no cambia nada.
///
/// Las zonas que ya no están en el catálogo se conservan, porque puede haber publicaciones
/// antiguas en ellas; se distinguen por su `catalog_version`.
///
/// # Errors
/// `E_ZONES_FILE` si la lista no es la del índice, `E_ZONES_OLD` si la base ya tiene un
/// catálogo más nuevo, `E_DB` si falla la base de datos.
pub async fn store(pool: &PgPool, manifest: &Manifest, catalog: &[u8]) -> Result<Loaded, DbError> {
    let db = |e: sqlx::Error| DbError::from_sqlx("E_DB", &e);
    let zones = manifest.zones(catalog).map_err(zone_error)?.len();
    let text = std::str::from_utf8(catalog).map_err(|_| zone_error(ZoneError::Format))?;
    let version = i32::try_from(manifest.catalog).map_err(|_| zone_error(ZoneError::TooLarge))?;

    let mut tx = pool.begin().await.map_err(db)?;
    // Dos cargas a la vez no se mezclan; las lecturas siguen.
    sqlx::query!("LOCK TABLE zones IN SHARE ROW EXCLUSIVE MODE")
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    let current = sqlx::query_scalar!("SELECT max(catalog_version) FROM zones")
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
    if current.is_some_and(|c| c > version) {
        return Err(DbError {
            code: "E_ZONES_OLD",
            detail: "la base de datos ya tiene un catálogo de zonas más nuevo".to_owned(),
        });
    }
    sqlx::query!(
        "INSERT INTO zones (id, level, parent_id, names, country, catalog_version)
         SELECT z.id, z.level, z.parent, z.names, z.country, $2
         FROM jsonb_to_recordset($1::text::jsonb)
           AS z(id text, level smallint, parent text, names jsonb, country text)
         ON CONFLICT (id) DO UPDATE SET
           level = EXCLUDED.level, parent_id = EXCLUDED.parent_id, names = EXCLUDED.names,
           country = EXCLUDED.country, catalog_version = EXCLUDED.catalog_version",
        text,
        version
    )
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    tx.commit().await.map_err(db)?;
    Ok(Loaded {
        catalog: version,
        zones,
    })
}
