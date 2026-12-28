//! Carga del catálogo de zonas en PostgreSQL (F1-T06).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};

use serde_json::json;
use social_gateway::zones;
use social_zones::{CATALOG_FILE, FileEntry, Manifest};
use sqlx::PgPool;

fn published() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/zones")
}

/// Catálogo inventado de dos zonas.
fn catalog(version: u32, name: &str) -> (Manifest, Vec<u8>) {
    let bytes = json!([
        {"id": "z_000000000000", "level": 0, "names": {"es": "Global"}, "source": "fixed"},
        {"id": "z_000000000001", "level": 1, "parent": "z_000000000000",
         "names": {"es": name}, "source": "fixed"},
    ])
    .to_string()
    .into_bytes();
    let manifest = Manifest {
        catalog: version,
        license: "ODbL-1.0".into(),
        sources: vec![],
        files: vec![FileEntry::of(CATALOG_FILE, &bytes)],
    };
    (manifest, bytes)
}

async fn name_and_version(pool: &PgPool, id: &str) -> (String, i32) {
    sqlx::query_as("SELECT names->>'es', catalog_version FROM zones WHERE id = $1")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn loads_the_published_catalog_twice(pool: PgPool) {
    let first = zones::load(&pool, &published()).await.unwrap();
    assert_eq!(zones::load(&pool, &published()).await.unwrap(), first);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM zones")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(usize::try_from(count).unwrap(), first.zones);
    // Chapinero está en Bogotá, Bogotá en Colombia, y así hasta la zona global.
    let path: Vec<String> = sqlx::query_scalar(
        "WITH RECURSIVE up AS (
           SELECT id, level, parent_id, names FROM zones WHERE names->>'es' = 'Chapinero' AND level = 4
           UNION ALL
           SELECT z.id, z.level, z.parent_id, z.names FROM zones z JOIN up ON z.id = up.parent_id
         ) SELECT names->>'es' FROM up ORDER BY level DESC",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        path,
        [
            "Chapinero",
            "Bogotá",
            "Colombia",
            "América del Sur",
            "Global"
        ]
    );
}

#[sqlx::test]
async fn a_newer_catalog_updates_and_an_older_one_is_rejected(pool: PgPool) {
    let (old, old_bytes) = catalog(1, "Antes");
    let (new, new_bytes) = catalog(2, "Después");
    zones::store(&pool, &old, &old_bytes).await.unwrap();
    zones::store(&pool, &new, &new_bytes).await.unwrap();
    let id = "z_000000000001";
    assert_eq!(name_and_version(&pool, id).await, ("Después".into(), 2));
    let err = zones::store(&pool, &old, &old_bytes).await.unwrap_err();
    assert_eq!(err.code, "E_ZONES_OLD");
    assert_eq!(name_and_version(&pool, id).await, ("Después".into(), 2));
}

#[sqlx::test]
async fn an_unexpected_catalog_changes_nothing(pool: PgPool) {
    let (manifest, mut bytes) = catalog(1, "Prueba");
    bytes.push(b' ');
    let err = zones::store(&pool, &manifest, &bytes).await.unwrap_err();
    assert_eq!(err.code, "E_ZONES_FILE");
    let missing = published().join("no-existe");
    let err = zones::load(&pool, &missing).await.unwrap_err();
    assert_eq!(err.code, "E_ZONES_READ");
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM zones")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
}
