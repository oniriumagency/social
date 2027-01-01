//! Base de datos: migraciones, comprobación del esquema y particiones (F1-T02).
//!
//! Corren contra un PostgreSQL real: cada prueba recibe una base de datos efímera con las
//! migraciones aplicadas (`docs/14`). Necesitan `DATABASE_URL` (`pnpm dev:infra` en local).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::{BTreeSet, HashMap};

use social_gateway::db::{self, ENV_DATABASE_URL, ENV_DB_MAX_CONNECTIONS};
use social_gateway::partitions;
use social_gateway::{DbConfig, DbError};
use sqlx::{Connection, PgPool, Row};

// Primer segundo de cada mes, en UTC.
const NOV_2026: i64 = 1_793_491_200;
const DEC_2026: i64 = 1_796_083_200;
const JAN_2027: i64 = 1_798_761_600;
const FEB_2027: i64 = 1_801_440_000;
const MAR_2027: i64 = 1_803_859_200;
const APR_2027: i64 = 1_806_537_600;
const MID_DEC_2026: i64 = DEC_2026 + 14 * 86_400 + 3_600;

const TABLES: &[&str] = &[
    "accounts",
    "attestations",
    "device_grants",
    "events",
    "follows",
    "media",
    "moderation",
    "post_media",
    "post_zones",
    "posts",
    "profiles",
    "reactions",
    "reports",
    "reposts",
    "zone_stats",
    "zones",
];

async fn partition_bounds(db: impl sqlx::PgExecutor<'_>) -> Vec<(String, String)> {
    sqlx::query(
        "SELECT c.relname::text AS name, pg_get_expr(c.relpartbound, c.oid) AS bound
         FROM pg_inherits i JOIN pg_class c ON c.oid = i.inhrelid
         WHERE i.inhparent = 'post_zones'::regclass ORDER BY 1",
    )
    .fetch_all(db)
    .await
    .unwrap()
    .into_iter()
    .map(|r| (r.get("name"), r.get("bound")))
    .collect()
}

fn bound(from: i64, to: i64) -> String {
    format!("FOR VALUES FROM ('{from}') TO ('{to}')")
}

async fn insert_post_zone(pool: &PgPool, created_at: i64) -> Result<String, sqlx::Error> {
    sqlx::query(
        "INSERT INTO post_zones (zone_id, created_at, post_id) VALUES ('co-bog', $1, $2)
         RETURNING tableoid::regclass::text AS part",
    )
    .bind(created_at)
    .bind(vec![7_u8; 32])
    .fetch_one(pool)
    .await
    .map(|r| r.get("part"))
}

fn sqlstate(err: &sqlx::Error) -> String {
    err.as_database_error()
        .and_then(|e| e.code())
        .map(|c| c.into_owned())
        .unwrap_or_default()
}

// --- Migraciones y esquema ---

#[sqlx::test]
async fn migrations_create_the_gateway_tables(pool: PgPool) {
    let rows = sqlx::query(
        "SELECT c.relname::text AS name FROM pg_class c
         JOIN pg_namespace n ON n.oid = c.relnamespace
         WHERE n.nspname = current_schema() AND c.relkind IN ('r', 'p') AND NOT c.relispartition
           AND c.relname <> '_sqlx_migrations'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let names: BTreeSet<String> = rows.iter().map(|r| r.get("name")).collect();
    let expected: BTreeSet<String> = TABLES.iter().map(|t| (*t).to_owned()).collect();
    assert_eq!(names, expected);

    let kind: String =
        sqlx::query_scalar("SELECT relkind::text FROM pg_class WHERE relname = 'post_zones'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(kind, "p", "post_zones must be a partitioned table");
}

/// I-4: ninguna columna puede guardar una IP.
#[sqlx::test]
async fn no_column_can_hold_an_ip_address(pool: PgPool) {
    let rows = sqlx::query(
        "SELECT table_name::text AS t, column_name::text AS c, data_type::text AS d
         FROM information_schema.columns WHERE table_schema = current_schema()",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert!(!rows.is_empty());
    for row in rows {
        let (t, c, d): (String, String, String) = (row.get("t"), row.get("c"), row.get("d"));
        assert!(
            !matches!(d.as_str(), "inet" | "cidr" | "macaddr" | "macaddr8"),
            "{t}.{c} has network type {d}"
        );
        let words: Vec<&str> = c.split('_').collect();
        assert!(
            !words
                .iter()
                .any(|w| matches!(*w, "ip" | "addr" | "address" | "agent")),
            "{t}.{c} looks like a network identifier"
        );
    }
}

#[sqlx::test]
async fn ids_must_be_32_bytes(pool: PgPool) {
    let err = sqlx::query(
        "INSERT INTO events (id, account, signer, kind, created_at, raw)
         VALUES ($1, $2, $2, 'post.create', 1, '{}')",
    )
    .bind(vec![1_u8; 31])
    .bind(vec![2_u8; 32])
    .execute(&pool)
    .await
    .expect_err("31-byte id");
    assert_eq!(sqlstate(&err), "23514");
}

#[sqlx::test]
async fn check_schema_accepts_a_migrated_database(pool: PgPool) {
    db::check_schema(&pool).await.expect("migrated");
}

#[sqlx::test]
async fn migrate_is_idempotent(pool: PgPool) {
    db::migrate(&pool).await.expect("second run");
    db::check_schema(&pool).await.expect("still migrated");
}

#[sqlx::test(migrations = false)]
async fn check_schema_rejects_a_database_without_migrations(pool: PgPool) {
    let err = db::check_schema(&pool).await.expect_err("empty database");
    assert_eq!(err.code, "E_DB_SCHEMA");
    assert!(err.detail.contains("pnpm db:migrate"), "{err}");

    db::migrate(&pool).await.expect("migrate");
    db::check_schema(&pool).await.expect("after migrate");
}

#[sqlx::test]
async fn check_schema_rejects_a_missing_migration(pool: PgPool) {
    sqlx::query("DELETE FROM _sqlx_migrations")
        .execute(&pool)
        .await
        .unwrap();
    let err = db::check_schema(&pool).await.expect_err("missing");
    assert_eq!(err.code, "E_DB_SCHEMA");
    assert!(err.detail.contains("falta la migración"), "{err}");
}

#[sqlx::test]
async fn check_schema_rejects_an_edited_migration(pool: PgPool) {
    sqlx::query("UPDATE _sqlx_migrations SET checksum = '\\x00'")
        .execute(&pool)
        .await
        .unwrap();
    let err = db::check_schema(&pool).await.expect_err("edited");
    assert_eq!(err.code, "E_DB_SCHEMA");
    assert!(err.detail.contains("no coincide"), "{err}");
}

#[sqlx::test]
async fn check_schema_rejects_a_half_applied_migration(pool: PgPool) {
    sqlx::query("UPDATE _sqlx_migrations SET success = false")
        .execute(&pool)
        .await
        .unwrap();
    let err = db::check_schema(&pool).await.expect_err("dirty");
    assert_eq!(err.code, "E_DB_SCHEMA");
    assert!(err.detail.contains("a medias"), "{err}");
}

/// Un binario anterior convive con una migración nueva (compatibles hacia atrás).
#[sqlx::test]
async fn check_schema_accepts_a_newer_migration(pool: PgPool) {
    sqlx::query(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
         VALUES (99991231000000, 'future', true, '\\x01', 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    db::check_schema(&pool).await.expect("newer migration");
}

// --- Particiones ---

#[sqlx::test]
async fn ensure_creates_previous_current_and_two_next_months(pool: PgPool) {
    assert!(
        partition_bounds(&pool).await.is_empty(),
        "migration creates none"
    );

    let created = partitions::ensure(&pool, MID_DEC_2026).await.unwrap();
    assert_eq!(created, 4);
    assert_eq!(
        partition_bounds(&pool).await,
        vec![
            ("post_zones_2026_11".to_owned(), bound(NOV_2026, DEC_2026)),
            ("post_zones_2026_12".to_owned(), bound(DEC_2026, JAN_2027)),
            ("post_zones_2027_01".to_owned(), bound(JAN_2027, FEB_2027)),
            ("post_zones_2027_02".to_owned(), bound(FEB_2027, MAR_2027)),
        ]
    );

    assert_eq!(
        partitions::ensure(&pool, MID_DEC_2026).await.unwrap(),
        0,
        "idempotent"
    );
}

#[sqlx::test]
async fn ensure_crosses_the_year_and_only_adds_what_is_missing(pool: PgPool) {
    partitions::ensure(&pool, MID_DEC_2026).await.unwrap();
    // Un mes después solo falta marzo de 2027.
    let created = partitions::ensure(&pool, JAN_2027 + 10 * 86_400)
        .await
        .unwrap();
    assert_eq!(created, 1);
    let names: Vec<String> = partition_bounds(&pool)
        .await
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    assert_eq!(names.last().map(String::as_str), Some("post_zones_2027_03"));
    let (_, last) = partition_bounds(&pool).await.pop().unwrap();
    assert_eq!(last, bound(MAR_2027, APR_2027));
}

#[sqlx::test]
async fn rows_land_in_their_month_and_out_of_range_rows_are_rejected(pool: PgPool) {
    partitions::ensure(&pool, MID_DEC_2026).await.unwrap();
    assert_eq!(
        insert_post_zone(&pool, DEC_2026).await.unwrap(),
        "post_zones_2026_12"
    );
    assert_eq!(
        insert_post_zone(&pool, DEC_2026 - 1).await.unwrap(),
        "post_zones_2026_11"
    );
    assert_eq!(
        insert_post_zone(&pool, MAR_2027 - 1).await.unwrap(),
        "post_zones_2027_02"
    );

    let err = insert_post_zone(&pool, MAR_2027)
        .await
        .expect_err("no partition");
    assert_eq!(sqlstate(&err), "23514");
}

/// Los meses son UTC aunque la sesión use otra zona horaria.
#[sqlx::test]
async fn months_are_utc_whatever_the_session_time_zone(pool: PgPool) {
    let mut conn = pool.acquire().await.unwrap();
    sqlx::query("SET TimeZone = 'America/Bogota'")
        .execute(&mut *conn)
        .await
        .unwrap();
    let created: i32 = sqlx::query_scalar("SELECT ensure_post_zones_partitions($1, 0)")
        .bind(DEC_2026)
        .fetch_one(&mut *conn)
        .await
        .unwrap();
    assert_eq!(created, 2);
    drop(conn);
    assert_eq!(
        partition_bounds(&pool).await,
        vec![
            ("post_zones_2026_11".to_owned(), bound(NOV_2026, DEC_2026)),
            ("post_zones_2026_12".to_owned(), bound(DEC_2026, JAN_2027)),
        ]
    );
}

#[sqlx::test]
async fn invalid_arguments_are_rejected(pool: PgPool) {
    for sql in [
        "SELECT ensure_post_zones_partition(1796083201)",
        "SELECT ensure_post_zones_partition(-1)",
        "SELECT ensure_post_zones_partitions(-1, 2)",
        "SELECT ensure_post_zones_partitions(1796083200, 25)",
        "SELECT ensure_post_zones_partitions(1796083200, -1)",
    ] {
        let err = sqlx::query(sql).execute(&pool).await.expect_err(sql);
        assert_eq!(sqlstate(&err), "22023", "{sql}");
    }
    assert!(partition_bounds(&pool).await.is_empty());
}

/// Varias pasarelas arrancando a la vez no chocan al crear particiones. Las conexiones se
/// abren antes y una barrera suelta todas las llamadas juntas, para que se solapen de verdad.
#[sqlx::test]
async fn concurrent_calls_create_each_partition_once(pool: PgPool) {
    const N: usize = 8;
    let options = (*pool.connect_options()).clone();
    let barrier = std::sync::Arc::new(tokio::sync::Barrier::new(N));
    let mut tasks = Vec::new();
    for _ in 0..N {
        let mut conn = sqlx::PgConnection::connect_with(&options).await.unwrap();
        let barrier = barrier.clone();
        tasks.push(tokio::spawn(async move {
            barrier.wait().await;
            let r: Result<i32, sqlx::Error> =
                sqlx::query_scalar("SELECT ensure_post_zones_partitions($1, 2)")
                    .bind(MID_DEC_2026)
                    .fetch_one(&mut conn)
                    .await;
            conn.close().await.unwrap();
            r
        }));
    }
    let mut total = 0;
    for t in tasks {
        total += t.await.unwrap().expect("no error under concurrency");
    }
    assert_eq!(total, 4);
    assert_eq!(partition_bounds(&pool).await.len(), 4);
}

#[test]
fn the_scheduled_task_runs_every_hour() {
    assert_eq!(
        partitions::MAINTENANCE_INTERVAL,
        std::time::Duration::from_secs(3_600)
    );
}

/// El arranque se niega a servir con una base sin migrar.
#[sqlx::test(migrations = false)]
async fn start_refuses_a_database_without_migrations(pool: PgPool) {
    let err = partitions::start(&pool, partitions::MAINTENANCE_INTERVAL)
        .await
        .expect_err("unmigrated database");
    assert_eq!(err.code, "E_DB_SCHEMA");
}

/// El arranque asegura las particiones y la tarea programada repone las que falten.
#[sqlx::test]
async fn start_ensures_partitions_and_the_scheduled_task_restores_them(pool: PgPool) {
    let every = std::time::Duration::from_millis(100);
    let task = partitions::start(&pool, every).await.expect("start");
    let before = partition_bounds(&pool).await;
    assert_eq!(before.len(), 4, "{before:?}");

    let (last, _) = before.last().cloned().unwrap();
    // Nombre leído del catálogo, con la forma post_zones_AAAA_MM.
    assert!(
        last.starts_with("post_zones_")
            && last[11..].chars().all(|c| c.is_ascii_digit() || c == '_')
    );
    // En una transacción: si no, la tarea puede reponerla antes de que se cuenten.
    let mut tx = pool.begin().await.unwrap();
    sqlx::query(sqlx::AssertSqlSafe(format!("DROP TABLE {last}")))
        .execute(&mut *tx)
        .await
        .unwrap();
    assert_eq!(partition_bounds(&mut *tx).await.len(), 3);
    tx.commit().await.unwrap();

    let mut restored = false;
    for _ in 0..50 {
        tokio::time::sleep(every).await;
        if partition_bounds(&pool).await == before {
            restored = true;
            break;
        }
    }
    assert!(!task.is_finished(), "the scheduled task must keep running");
    task.abort();
    assert!(restored, "the scheduled task did not recreate {last}");
}

#[sqlx::test]
async fn run_once_keeps_partitions_current(pool: PgPool) {
    partitions::run_once(&pool).await;
    let names: Vec<String> = partition_bounds(&pool)
        .await
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    assert_eq!(names.len(), 4, "{names:?}");
}

// --- Configuración y errores sin secretos ---

fn load(vars: &[(&str, &str)]) -> Result<DbConfig, DbError> {
    let map: HashMap<String, String> = vars
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    DbConfig::from_lookup(|k| map.get(k).cloned())
}

#[test]
fn database_url_is_required_and_never_echoed() {
    let err = load(&[]).expect_err("missing");
    assert_eq!(err.code, "E_CONFIG");
    assert!(err.detail.contains(ENV_DATABASE_URL));

    for bad in [
        "mysql://u:hunter2@db/x",
        "hunter2",
        "postgres://u:hunter2@db:notaport/x",
    ] {
        let err = load(&[(ENV_DATABASE_URL, bad)]).expect_err(bad);
        assert_eq!(err.code, "E_CONFIG");
        assert!(!err.to_string().contains("hunter2"), "{err}");
    }

    for bad in ["0", "201", "hunter2"] {
        let err = load(&[
            (ENV_DATABASE_URL, "postgres://u:p@localhost/x"),
            (ENV_DB_MAX_CONNECTIONS, bad),
        ])
        .expect_err(bad);
        assert_eq!(err.code, "E_CONFIG");
        assert!(err.detail.contains(ENV_DB_MAX_CONNECTIONS));
        assert!(!err.to_string().contains("hunter2"));
    }
}

#[test]
fn config_debug_hides_the_password() {
    let c = load(&[
        (ENV_DATABASE_URL, "postgres://u:hunter2@localhost:5432/x"),
        (ENV_DB_MAX_CONNECTIONS, "7"),
    ])
    .expect("config");
    assert_eq!(c.max_connections, 7);
    let shown = format!("{c:?}");
    assert!(!shown.contains("hunter2"), "{shown}");
    assert!(!shown.contains("localhost"), "{shown}");
}

#[tokio::test]
async fn connection_errors_do_not_leak_the_url() {
    // Puerto 1: nadie escucha; falla rápido sin salir de la máquina.
    let c = load(&[(ENV_DATABASE_URL, "postgres://u:hunter2@127.0.0.1:1/x")]).expect("config");
    let err = c.connect().await.expect_err("nothing listens on port 1");
    assert_eq!(err.code, "E_DB_CONNECT");
    let shown = err.to_string();
    assert!(
        !shown.contains("hunter2") && !shown.contains("127.0.0.1"),
        "{shown}"
    );
}

/// ADR-025: la contraseña del rol se guarda con SCRAM, así que PostgreSQL nunca pide al
/// cliente el inicio de sesión con MD5. Vale para la base local y para la de CI.
#[sqlx::test]
async fn the_database_role_uses_scram_not_md5(pool: PgPool) {
    let stored: Option<String> = sqlx::query_scalar(
        "SELECT left(rolpassword, 14) FROM pg_authid WHERE rolname = current_user",
    )
    .fetch_one(&pool)
    .await
    .expect("the test role can read pg_authid (it must be a superuser to create test databases)");
    assert_eq!(stored.as_deref(), Some("SCRAM-SHA-256$"));
}

#[sqlx::test]
async fn authentication_errors_do_not_leak_the_password(pool: PgPool) {
    let options = (*pool.connect_options()).clone().password("hunter2-wrong");
    let err = sqlx::PgConnection::connect_with(&options)
        .await
        .expect_err("wrong password");
    let shown = db::describe(&err);
    // PostgreSQL responde 28P01 y cierra. En Windows el cierre puede llegar como un reinicio
    // de la conexión antes de que el cliente lea la respuesta.
    // Solo en Windows se acepta el reinicio; en el resto tiene que llegar el 28P01.
    let reset_on_windows = cfg!(windows) && shown.starts_with("error de red");
    assert!(
        shown.contains("SQLSTATE 28P01") || reset_on_windows,
        "{shown}"
    );
    assert!(!shown.contains("hunter2"), "{shown}");
}

/// La migración de F1-T03 solo convierte tablas vacías: con filas de antes, falla entera
/// en vez de convertir datos en silencio.
#[sqlx::test(migrations = false)]
async fn the_ingest_history_migration_refuses_existing_rows(pool: PgPool) {
    let dir = format!("{}/migrations", env!("CARGO_MANIFEST_DIR"));
    let read = |name: &str| std::fs::read_to_string(format!("{dir}/{name}")).unwrap();
    sqlx::raw_sql(sqlx::AssertSqlSafe(read(
        "20261212000000_initial_schema.sql",
    )))
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO events (id, account, signer, kind, created_at, raw)
         VALUES ($1, $1, $1, 'post.create', 0, '{}'::jsonb)",
    )
    .bind(vec![1u8; 32])
    .execute(&pool)
    .await
    .unwrap();
    let err = sqlx::raw_sql(sqlx::AssertSqlSafe(read(
        "20261213000000_ingest_history.sql",
    )))
    .execute(&pool)
    .await
    .expect_err("must refuse existing rows");
    assert!(err.to_string().contains("deben estar vacías"), "{err}");
    // Nada cambió: raw sigue siendo jsonb.
    let ty: String = sqlx::query_scalar(
        "SELECT data_type FROM information_schema.columns WHERE table_name = 'events' AND column_name = 'raw'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(ty, "jsonb");
}

/// La migración de F1-T08 no deja publicaciones sin nivel, que no saldrían en ningún feed.
#[sqlx::test(migrations = false)]
async fn the_posts_level_migration_refuses_existing_posts(pool: PgPool) {
    let dir = format!("{}/migrations", env!("CARGO_MANIFEST_DIR"));
    let run = async |name: &str| {
        let sql = std::fs::read_to_string(format!("{dir}/{name}")).unwrap();
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql)).execute(&pool).await
    };
    run("20261212000000_initial_schema.sql").await.unwrap();
    run("20261213000000_ingest_history.sql").await.unwrap();
    sqlx::query(
        "INSERT INTO events (id, account, signer, kind, created_at, raw)
         VALUES ($1, $1, $1, 'post.create', 0, '{}')",
    )
    .bind(vec![1u8; 32])
    .execute(&pool)
    .await
    .unwrap();
    let last = "20261229000000_posts_level.sql";
    let err = run(last).await.expect_err("must refuse existing posts");
    assert!(
        err.to_string().contains("publicaciones anteriores"),
        "{err}"
    );

    // Los demás eventos no estorban.
    sqlx::query("UPDATE events SET kind = 'account.profile'")
        .execute(&pool)
        .await
        .unwrap();
    run(last).await.unwrap();
}
