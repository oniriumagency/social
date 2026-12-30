//! Prueba de carga del feed por zona (`docs/14`, F1-T08), con publicaciones inventadas.
//!
//! - `seed <n>`: llena una base recién migrada y con el catálogo cargado (`pnpm db:zones`).
//! - `measure`: arranca la pasarela, pide páginas de zonas y fechas al azar por HTTP y dice
//!   cuánto tardan. También cuenta la gente activa.
//!
//! Los eventos no llevan una firma de verdad: solo sirven para medir la base de datos.

use std::error::Error;
use std::time::{Duration, Instant};

use social_gateway::{AppState, DbConfig, Keys, activity, db, serve};
use sqlx::PgPool;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

type Failure = Box<dyn Error + Send + Sync>;

/// Publicaciones por transacción.
const BATCH: i64 = 250_000;
/// Meses hacia atrás en los que se reparten.
const MONTHS: i32 = 12;
const READERS: usize = 8;
const PAGES_PER_READER: usize = 250;

#[tokio::main]
async fn main() -> Result<(), Failure> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let pool = DbConfig::from_env()?.connect().await?;
    db::check_schema(&pool).await?;
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["seed", n] => seed(&pool, n.parse()?).await,
        ["measure"] => measure(pool).await,
        _ => Err("uso: feed_load seed <n> | feed_load measure".into()),
    }
}

async fn seed(pool: &PgPool, total: i64) -> Result<(), Failure> {
    let (used, zones): (bool, i64) =
        sqlx::query_as("SELECT EXISTS (SELECT 1 FROM events), (SELECT count(*) FROM zones)")
            .fetch_one(pool)
            .await?;
    if used || zones == 0 {
        return Err("hace falta una base sin eventos y con el catálogo de zonas".into());
    }
    sqlx::query(
        "SELECT ensure_post_zones_partition(extract(epoch FROM
           (date_trunc('month', now() AT TIME ZONE 'UTC') - make_interval(months => i))
           AT TIME ZONE 'UTC')::bigint)
         FROM generate_series(0, $1 + 1) i",
    )
    .bind(MONTHS)
    .execute(pool)
    .await?;
    let mut done = 0;
    while done < total {
        let until = total.min(done + BATCH);
        // Pocas zonas y pocas cuentas concentran casi todo, como en la realidad. Van en orden de
        // fecha, como llegarían.
        sqlx::query(
            "WITH RECURSIVE up AS (
               SELECT id AS leaf, id AS zone, parent_id FROM zones WHERE level IN (4, 5)
               UNION
               SELECT up.leaf, z.id, z.parent_id FROM up JOIN zones z ON z.id = up.parent_id
             ), leaves AS (
               SELECT leaf, array_agg(zone) AS path, row_number() OVER (ORDER BY md5(leaf)) AS n
               FROM up GROUP BY leaf
             ), new AS MATERIALIZED (
               SELECT sha256(int8send(i)) AS id,
                      sha256(int8send((random() ^ 2 * 500000)::bigint)) AS account,
                      extract(epoch FROM now())::bigint
                        - ((1 - i::float8 / $3) * $4 * 30 * 86400)::bigint AS at,
                      1 + (random() ^ 3 * ((SELECT count(*) FROM leaves) - 1))::bigint AS n
               FROM generate_series($1 + 1, $2) i
             ), stored AS (
               INSERT INTO events (id, account, signer, kind, created_at, raw)
               SELECT id, account, account, 'post.create', at,
                      convert_to(repeat(md5(id::text), 15), 'UTF8') FROM new
             ), projected AS (
               INSERT INTO posts (id, account, zone_id, zone_mode, lang, created_at, level)
               SELECT id, account, leaf, 'home', 'es', at, 2 FROM new JOIN leaves USING (n)
             )
             INSERT INTO post_zones (zone_id, created_at, post_id)
             SELECT unnest(path), at, id FROM new JOIN leaves USING (n)",
        )
        .bind(done)
        .bind(until)
        .bind(total)
        .bind(MONTHS)
        .execute(pool)
        .await?;
        done = until;
        eprintln!("{done} de {total}");
    }
    sqlx::query("ANALYZE").execute(pool).await?;
    Ok(())
}

async fn measure(pool: PgPool) -> Result<(), Failure> {
    let started = Instant::now();
    // Un día después, para que siempre toque.
    let now = social_gateway::partitions::now_unix() + activity::REFRESH_SECS;
    activity::refresh(&pool, now).await?;
    eprintln!("contar la gente activa: {:?}", started.elapsed());

    // Zonas con publicaciones y fechas al azar, de todo el periodo.
    let requests: Vec<String> = sqlx::query_scalar(
        "SELECT '/v1/feed?limit=50&zone=' || z.id || CASE WHEN random() < 0.3 THEN '' ELSE
           '&cursor=' || encode(int8send(extract(epoch FROM now())::bigint
             - (random() * $1 * 30 * 86400)::bigint) || sha256(int8send(i)), 'hex') END
         FROM generate_series(1, $2) i
         JOIN LATERAL (
           SELECT id FROM zones JOIN zone_stats ON zone_id = id
           WHERE active_accounts_30d > 0 AND i = i ORDER BY random() LIMIT 1
         ) z ON true",
    )
    .bind(MONTHS)
    .bind(i32::try_from(READERS * PAGES_PER_READER)?)
    .fetch_all(&pool)
    .await?;

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let state = AppState::new(pool, Keys::default());
    let server = tokio::spawn(serve(
        listener,
        state,
        std::future::pending(),
        Duration::ZERO,
    ));
    let readers: Vec<_> = requests
        .chunks(PAGES_PER_READER)
        .map(|uris| {
            let uris = uris.to_vec();
            tokio::spawn(async move {
                let mut took = Vec::new();
                for uri in uris {
                    let started = Instant::now();
                    let mut stream = TcpStream::connect(addr).await?;
                    let ask = format!(
                        "GET {uri} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
                    );
                    stream.write_all(ask.as_bytes()).await?;
                    let mut answer = Vec::new();
                    stream.read_to_end(&mut answer).await?;
                    took.push(started.elapsed());
                    if !answer.starts_with(b"HTTP/1.1 200") {
                        return Err(Failure::from("la pasarela no contestó 200"));
                    }
                }
                Ok(took)
            })
        })
        .collect();
    let mut took = Vec::new();
    for reader in readers {
        took.extend(reader.await??);
    }
    server.abort();
    took.sort_unstable();
    let at = |percent: usize| took.get((took.len() * percent / 100).min(took.len() - 1));
    eprintln!(
        "{} páginas de 50 con {READERS} lectores: p50 {:?}, p95 {:?}, máximo {:?}",
        took.len(),
        at(50).ok_or("sin medidas")?,
        at(95).ok_or("sin medidas")?,
        at(100).ok_or("sin medidas")?,
    );
    Ok(())
}
