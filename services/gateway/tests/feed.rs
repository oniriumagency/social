//! Feed por zona, gente activa y zonas abiertas (F1-T08).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use social_core::MAX_EVENT_BYTES;
use social_core::vectors::{T0, ZONE, load_context};
use social_gateway::activity::{self, Activity};
use social_gateway::{AppState, Keys, app, feed};
use sqlx::PgPool;
use tower::ServiceExt;

use common::{THEIRS, key_for, list_service, load_zones, post, suite, zone_post};

const DAY: i64 = 86_400;

async fn get(state: &AppState, uri: &str) -> (StatusCode, Value) {
    let req = Request::builder().uri(uri).body(Body::empty()).unwrap();
    let res = app(state.clone()).oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).expect("json body"))
}

fn texts(page: &Value) -> Vec<&str> {
    let events = page["events"].as_array().unwrap();
    events.iter().map(|e| e.as_str().unwrap()).collect()
}

/// Pasarela con el catálogo inventado y una cuenta que puede publicar, con su dispositivo.
async fn author(pool: &PgPool) -> (AppState, [u8; 32], social_crypto::SigningKey) {
    load_zones(pool).await;
    let ctx = load_context(&suite("validation.json")).unwrap();
    let (&(account, device), _) = ctx.grants.iter().next().unwrap();
    sqlx::query(
        "INSERT INTO device_grants (account, device, caps, granted_at, expires_at)
         VALUES ($1, $2, '{post.create}', $3, $4)",
    )
    .bind(&account[..])
    .bind(&device[..])
    .bind(T0 - DAY)
    .bind(T0 + DAY)
    .execute(pool)
    .await
    .unwrap();
    let levels = list_service(THEIRS, |_, _| 2).await;
    let state = AppState::new(pool.clone(), Keys::default())
        .with_levels(Some(levels))
        .with_clock(|| T0);
    (state, account, key_for(device))
}

/// Publica sin pasar por HTTP: solo las tablas que se leen después.
async fn seed(pool: &PgPool, n: u32, zone: &str, at: i64, raw: &[u8]) {
    let id = [&[0; 28][..], &n.to_be_bytes()].concat();
    sqlx::query(
        "INSERT INTO events (id, account, signer, kind, created_at, raw)
         VALUES ($1, $1, $1, 'post.create', $2, $3)",
    )
    .bind(&id)
    .bind(at)
    .bind(raw)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO post_zones (zone_id, created_at, post_id) VALUES ($1, $2, $3)")
        .bind(zone)
        .bind(at)
        .bind(&id)
        .execute(pool)
        .await
        .unwrap();
}

#[sqlx::test]
async fn a_post_reaches_the_feed_of_its_zone_and_of_all_that_contain_it(pool: PgPool) {
    let (state, account, device) = author(&pool).await;
    let raw = zone_post(account, &device, T0, ("z_00000000000b", "live"), None);
    let (status, body) = post(&state, raw.clone()).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let (status, _) = post(&state, raw.clone()).await;
    assert_eq!(status, StatusCode::OK, "repeating it adds nothing");

    let raw = String::from_utf8(raw).unwrap();
    for zone in [
        "z_00000000000b",
        ZONE,
        "z_city",
        "z_country",
        "z_continent",
        "z_global",
    ] {
        let (status, page) = get(&state, &format!("/v1/feed?zone={zone}")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(page["events"], json!([raw]), "{zone}");
        assert_eq!(page["posts"][0]["level"], 2, "{zone}");
    }
    for zone in ["z_00000000000c", "z_00000000000a"] {
        let (_, page) = get(&state, &format!("/v1/feed?zone={zone}")).await;
        let empty = json!({ "events": [], "posts": [], "authors": [] });
        assert_eq!(page, empty, "{zone}");
    }
    let row: (String, String, String, i16) =
        sqlx::query_as("SELECT zone_id, zone_mode, lang, level FROM posts")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        row,
        ("z_00000000000b".into(), "live".into(), "es".into(), 2)
    );

    // Una respuesta se guarda, pero no va al feed.
    let root = body["id"].as_str().unwrap();
    let reply = zone_post(account, &device, T0 + 1, (ZONE, "home"), Some(root));
    let (status, body) = post(&state, reply).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let (_, page) = get(&state, "/v1/feed?zone=z_global").await;
    assert_eq!(texts(&page).len(), 1);
    let replies: i64 = sqlx::query_scalar("SELECT count(*) FROM posts WHERE root = $1")
        .bind(hex::decode(root).unwrap())
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(replies, 1);

    // Lo borrado deja de salir.
    sqlx::query("UPDATE events SET raw = NULL, deleted_at = now()")
        .execute(&pool)
        .await
        .unwrap();
    let (_, page) = get(&state, "/v1/feed?zone=z_global").await;
    assert_eq!(page["events"], json!([]));
}

/// Si la zona no existe no queda nada a medias, y el mismo evento vale cuando exista.
#[sqlx::test]
async fn a_post_in_an_unknown_zone_is_not_stored(pool: PgPool) {
    let (state, account, device) = author(&pool).await;
    let zone = "z_000000000009";
    let raw = zone_post(account, &device, T0, (zone, "home"), None);
    let (status, body) = post(&state, raw.clone()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "E_ZONE_UNKNOWN");
    let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM events")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored, 0);

    sqlx::query(
        "INSERT INTO zones (id, level, parent_id, names, catalog_version)
         VALUES ($1, 5, $2, '{}', 2)",
    )
    .bind(zone)
    .bind(ZONE)
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(post(&state, raw).await.0, StatusCode::CREATED);
}

/// Recorre el feed entero página a página: sin repetir, sin saltarse nada aunque varias
/// publicaciones sean del mismo segundo, y cruzando el cambio de mes.
#[sqlx::test]
async fn pages_follow_each_other_without_gaps(pool: PgPool) {
    load_zones(&pool).await;
    let state = AppState::new(pool.clone(), Keys::default());
    let mut expected = Vec::new();
    for n in 0..23_u32 {
        // De a tres por instante, a lo largo de 35 días.
        let at = T0 + i64::from(n / 3) * 5 * DAY;
        seed(&pool, n, ZONE, at, format!("{{\"n\":{n}}}").as_bytes()).await;
        expected.push(format!("{{\"n\":{n}}}"));
    }
    expected.reverse();

    for limit in [1, 4, 23, 50] {
        let (mut seen, mut cursor) = (Vec::new(), String::new());
        loop {
            let uri = format!("/v1/feed?zone={ZONE}&limit={limit}{cursor}");
            let (status, page) = get(&state, &uri).await;
            assert_eq!(status, StatusCode::OK, "{page}");
            let events = texts(&page);
            assert!(!events.is_empty() && events.len() <= limit);
            seen.extend(events.into_iter().map(str::to_owned));
            match page.get("next") {
                Some(next) => cursor = format!("&cursor={}", next.as_str().unwrap()),
                None => break,
            }
        }
        assert_eq!(seen, expected, "limit {limit}");
    }
}

/// Unas publicaciones enormes acortan la página, no la hacen fallar.
#[sqlx::test]
async fn a_page_has_a_maximum_size(pool: PgPool) {
    load_zones(&pool).await;
    let state = AppState::new(pool.clone(), Keys::default());
    let huge = vec![b'"'; MAX_EVENT_BYTES];
    for n in 0..20 {
        seed(&pool, n, ZONE, T0, &huge).await;
    }
    let (_, first) = get(&state, &format!("/v1/feed?zone={ZONE}")).await;
    assert_eq!(texts(&first).len(), feed::MAX_PAGE_BYTES / MAX_EVENT_BYTES);
    assert!(first.to_string().len() < 1024 * 1024);
    let next = first["next"].as_str().unwrap();
    let (_, second) = get(&state, &format!("/v1/feed?zone={ZONE}&cursor={next}")).await;
    assert_eq!(texts(&second).len(), 4);
    assert!(second.get("next").is_none());
}

#[sqlx::test]
async fn a_bad_query_says_so_without_echoing_it(pool: PgPool) {
    load_zones(&pool).await;
    let state = AppState::new(pool, Keys::default());
    for query in [
        "",
        "?limit=5",
        "?zone=z_city&limit=0",
        "?zone=z_city&limit=51",
        "?zone=z_city&limit=999",
        "?zone=z_city&limit=SECRETO",
        "?zone=z_city&cursor=",
        "?zone=z_city&cursor=SECRETO",
        "?zone=z_city&cursor=00",
    ] {
        let (status, body) = get(&state, &format!("/v1/feed{query}")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}");
        assert_eq!(body["error"]["code"], "E_QUERY_INVALID", "{query}");
        assert!(!body.to_string().contains("SECRETO"));
    }
    for uri in ["/v1/feed?zone=z_nope", "/v1/zones/z_nope"] {
        let (status, body) = get(&state, uri).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body["error"]["code"], "E_NOT_FOUND");
    }
}

/// `accounts` cuentas distintas publican en la zona, dos veces cada una.
async fn publish(
    pool: &PgPool,
    zone: &str,
    mode: &str,
    level: i16,
    at: i64,
    accounts: std::ops::Range<i32>,
) {
    sqlx::query(
        "WITH new AS (
           INSERT INTO events (id, account, signer, kind, created_at, raw)
           SELECT sha256(convert_to(concat_ws('/', $1, $2, $3, $4, a, twice), 'UTF8')),
                  sha256(int4send(a)), sha256(int4send(a)), 'post.create', $4, '{}'
           FROM generate_series($5, $6 - 1) a, generate_series(1, 2) twice
           RETURNING id, account
         )
         INSERT INTO posts (id, account, zone_id, zone_mode, level, created_at)
         SELECT id, account, $1, $2, $3, $4 FROM new",
    )
    .bind(zone)
    .bind(mode)
    .bind(level)
    .bind(at)
    .bind(accounts.start)
    .bind(accounts.end)
    .execute(pool)
    .await
    .unwrap();
}

async fn open(state: &AppState) -> Vec<String> {
    let (status, body) = get(state, "/v1/zones/open").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    serde_json::from_value(body["zones"].clone()).unwrap()
}

async fn activity_of(state: &AppState, zone: &str) -> Value {
    get(state, &format!("/v1/zones/{zone}")).await.1["activity"].clone()
}

/// La decisión del responsable (ADR-051): la ciudad, siempre; la localidad, con 30 personas en
/// la ciudad; el barrio, con 30 en su localidad.
#[sqlx::test]
async fn zones_open_step_by_step(pool: PgPool) {
    load_zones(&pool).await;
    let state = AppState::new(pool.clone(), Keys::default());
    let mut now = T0;
    let always = ["z_city", "z_continent", "z_country", "z_global"];
    assert_eq!(open(&state).await, always, "before the first count");

    // 29 en la ciudad: no basta. Publican dos veces y cuentan una.
    publish(&pool, ZONE, "home", 2, now, 0..29).await;
    assert!(activity::refresh(&pool, now).await.unwrap());
    assert_eq!(open(&state).await, always);
    assert_eq!(activity_of(&state, "z_city").await, "under_30");

    // La número 30 publica desde otra localidad: se abren las dos, y ningún barrio.
    publish(&pool, "z_00000000000a", "live", 3, now, 29..30).await;
    now += DAY;
    assert!(activity::refresh(&pool, now).await.unwrap());
    let mut localities = [&always[..], &[ZONE, "z_00000000000a"]].concat();
    localities.sort_unstable();
    assert_eq!(open(&state).await, localities);
    assert_eq!(activity_of(&state, "z_city").await, "from_30_to_100");
    assert_eq!(activity_of(&state, ZONE).await, "under_30");

    // 30 en la localidad, contando a quien publica desde uno de sus barrios: se abren los dos.
    publish(&pool, "z_00000000000b", "home", 2, now, 40..41).await;
    now += DAY;
    assert!(activity::refresh(&pool, now).await.unwrap());
    let mut all: Vec<_> = common::CATALOG.iter().map(|z| z.0).collect();
    all.sort_unstable();
    assert_eq!(open(&state).await, all);

    // Un barrio que ya no está en el catálogo vigente no se abre.
    sqlx::query("UPDATE zones SET catalog_version = 2 WHERE id <> 'z_00000000000c'")
        .execute(&pool)
        .await
        .unwrap();
    all.retain(|id| *id != "z_00000000000c");
    assert_eq!(open(&state).await, all);

    // A los 30 días sin publicar, se vuelven a cerrar.
    now += 30 * DAY;
    assert!(activity::refresh(&pool, now).await.unwrap());
    assert_eq!(open(&state).await, always);
}

#[sqlx::test]
async fn low_levels_and_distant_posts_do_not_open_zones(pool: PgPool) {
    load_zones(&pool).await;
    let state = AppState::new(pool.clone(), Keys::default());
    publish(&pool, ZONE, "home", 1, T0, 0..40).await;
    publish(&pool, ZONE, "remote", 3, T0, 40..80).await;
    activity::refresh(&pool, T0).await.unwrap();
    assert_eq!(open(&state).await.len(), 4);
    assert_eq!(activity_of(&state, "z_global").await, "under_30");
}

/// Contar una vez al día impide ver cuándo exactamente llegó alguien.
#[sqlx::test]
async fn activity_is_counted_once_a_day(pool: PgPool) {
    // Sin catálogo todavía no hay nada que contar, y no gasta el turno del día.
    assert!(activity::refresh(&pool, T0).await.unwrap());
    load_zones(&pool).await;
    assert!(activity::refresh(&pool, T0).await.unwrap());
    let state = AppState::new(pool.clone(), Keys::default());
    publish(&pool, ZONE, "home", 2, T0, 0..30).await;
    assert!(!activity::refresh(&pool, T0 + DAY - 1).await.unwrap());
    assert_eq!(activity_of(&state, ZONE).await, "under_30");
    assert!(activity::refresh(&pool, T0 + DAY).await.unwrap());
    assert_eq!(activity_of(&state, ZONE).await, "from_30_to_100");
}

#[sqlx::test]
async fn a_zone_comes_with_what_contains_it_and_never_with_the_exact_number(pool: PgPool) {
    load_zones(&pool).await;
    let state = AppState::new(pool.clone(), Keys::default());
    publish(&pool, "z_00000000000b", "home", 2, T0, 0..117).await;
    activity::refresh(&pool, T0).await.unwrap();
    let (status, body) = get(&state, "/v1/zones/z_00000000000b").await;
    assert_eq!(status, StatusCode::OK);
    let zone = |id: &str, level: i16| json!({"id": id, "level": level, "names": {"es": id}});
    let mut expected = zone("z_00000000000b", 5);
    expected["activity"] = json!("over_100");
    expected["ancestors"] = json!([
        zone(ZONE, 4),
        zone("z_city", 3),
        zone("z_country", 2),
        zone("z_continent", 1),
        zone("z_global", 0),
    ]);
    assert_eq!(body, expected);
}

#[test]
fn intervals_have_no_gaps() {
    for (accounts, want) in [
        (0, Activity::Under30),
        (29, Activity::Under30),
        (30, Activity::From30To100),
        (100, Activity::From30To100),
        (101, Activity::Over100),
    ] {
        assert_eq!(Activity::of(accounts), want, "{accounts}");
    }
}
