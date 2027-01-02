//! Perfiles, «me gusta» y seguidos (F1-T10, ADR-056).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::collections::BTreeMap;

use axum::http::StatusCode;
use serde_json::{Value, json};
use social_core::Json;
use social_core::vectors::{CID, T0};
use social_gateway::media::{self, Media};
use sqlx::PgPool;

use common::world::{Author, Gateway, about, permission, refused, sign};
use common::{device_post, test_key};

fn content(fields: &[(&str, Json)]) -> BTreeMap<String, Json> {
    fields
        .iter()
        .map(|(k, v)| ((*k).to_owned(), v.clone()))
        .collect()
}

fn profile(who: &Author, at: i64, name: &str, avatar: Option<&str>) -> String {
    let mut fields = vec![("name", Json::from(name))];
    fields.extend(avatar.map(|cid| ("avatar", Json::from(cid))));
    sign(who, "account.profile", at, content(&fields))
}

fn react(who: &Author, at: i64, target: &str, value: &str) -> String {
    let fields = [("target", Json::from(target)), ("value", Json::from(value))];
    sign(who, "reaction.set", at, content(&fields))
}

fn follow(who: &Author, at: i64, account: [u8; 32], value: bool) -> String {
    let account = hex::encode(account);
    let fields = [
        ("target_account", Json::from(account.as_str())),
        ("value", Json::Bool(value)),
    ];
    sign(who, "follow.set", at, content(&fields))
}

fn hex_of(who: &Author) -> String {
    hex::encode(who.account)
}

async fn account(g: &Gateway, who: &Author) -> Value {
    let (status, body) = g.get(&format!("/v1/accounts/{}", hex_of(who))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    common::without_proofs(body)
}

async fn feed(g: &Gateway) -> Value {
    let (status, page) = g.get("/v1/feed?zone=z_city").await;
    assert_eq!(status, StatusCode::OK, "{page}");
    page
}

async fn add_image(g: &Gateway, uploaded_at: i64) {
    sqlx::query(
        "INSERT INTO media (cid, type, width, height, bytes, uploaded_at)
         VALUES ($1, 'image/png', 1, 1, 1, $2)",
    )
    .bind(CID)
    .bind(uploaded_at)
    .execute(&g.pool)
    .await
    .unwrap();
}

/// Vale el último perfil, llegue en el orden que llegue, y del anterior no queda nada.
#[sqlx::test]
async fn only_the_newest_profile_is_kept(pool: PgPool) {
    let g = Gateway::new(pool).await;
    assert_eq!(
        account(&g, &g.ana).await,
        json!({ "level": 2, "followers": 0 })
    );

    let old = profile(&g.ana, T0, "Ana", None);
    let old_id = g.send(&old).await.unwrap();
    let new = profile(&g.ana, T0 + 2, "Ana María", None);
    g.send(&new).await.unwrap();
    // Uno de antes que llega tarde, y el que ya se reemplazó, no cambian nada.
    for late in [&profile(&g.ana, T0 + 1, "Anita", None), &old] {
        g.send(late).await.unwrap();
        assert_eq!(account(&g, &g.ana).await["profile"], json!(new));
    }
    assert_eq!(
        g.count("SELECT count(*) FROM events WHERE kind = 'account.profile'")
            .await,
        1
    );
    let (status, _) = g.get(&format!("/v1/events/{old_id}")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

/// Dos del mismo segundo dan lo mismo en los dos órdenes.
#[sqlx::test]
async fn a_tie_does_not_depend_on_the_order(pool: PgPool) {
    let g = Gateway::new(pool).await;
    let (one, two) = (
        profile(&g.ana, T0, "Una", None),
        profile(&g.ana, T0, "Dos", None),
    );
    g.send(&one).await.unwrap();
    g.send(&two).await.unwrap();
    let first = account(&g, &g.ana).await["profile"].clone();
    sqlx::query("TRUNCATE profiles, events CASCADE")
        .execute(&g.pool)
        .await
        .unwrap();
    g.send(&two).await.unwrap();
    g.send(&one).await.unwrap();
    assert_eq!(account(&g, &g.ana).await["profile"], first);
}

/// La foto del perfil cuenta como usada mientras lo sea.
#[sqlx::test]
async fn an_avatar_is_served_and_kept_only_while_in_use(pool: PgPool) {
    let mut g = Gateway::new(pool).await;
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("avatars");
    std::fs::create_dir_all(&dir).unwrap();
    let folder = Media::new(dir.clone(), "unused".into());
    g.state = g.state.clone().with_media(Some(folder.clone()));
    let with_photo = profile(&g.ana, T0, "Ana", Some(CID));
    assert_eq!(
        g.send(&with_photo).await,
        refused(StatusCode::BAD_REQUEST, "E_MEDIA_MISSING")
    );

    add_image(&g, T0 - 2 * media::ORPHAN_SECS).await;
    let shard = dir.join(CID.get(3..5).unwrap());
    std::fs::create_dir_all(&shard).unwrap();
    std::fs::write(shard.join(CID), b"x").unwrap();
    g.send(&with_photo).await.unwrap();
    assert_eq!(media::clean_orphans(&g.pool, &folder, T0).await.unwrap(), 0);
    let uri = format!("/v1/media/{CID}");
    assert_eq!(g.status(&uri).await, StatusCode::OK);

    g.send(&profile(&g.ana, T0 + 1, "Ana", None)).await.unwrap();
    assert_eq!(g.status(&uri).await, StatusCode::NOT_FOUND);
    assert_eq!(media::clean_orphans(&g.pool, &folder, T0).await.unwrap(), 1);
}

#[sqlx::test]
async fn likes_are_counted_and_taken_back(pool: PgPool) {
    let g = Gateway::new(pool).await;
    let post = g.say(&g.ana, T0, "hola", None).await;
    let info =
        |likes| json!([{ "id": post.id, "level": 2, "replies": 0, "reposts": 0, "likes": likes }]);
    assert_eq!(feed(&g).await["posts"], info(0));

    let like = g.send(&react(&g.beto, T0, &post.id, "like")).await.unwrap();
    g.send(&react(&g.beto, T0 + 1, &post.id, "like"))
        .await
        .unwrap();
    g.send(&react(&g.ana, T0, &post.id, "like")).await.unwrap();
    assert_eq!(feed(&g).await["posts"], info(2));
    assert_eq!(g.thread(&post.id).await["posts"], info(2));

    g.send(&react(&g.beto, T0 + 3, &post.id, "")).await.unwrap();
    let none = json!({ "likes": [], "reposts": [] });
    assert_eq!(g.get_as(&g.beto, "/v1/mine").await.1, none);
    // Uno anterior que llega tarde no lo devuelve.
    g.send(&react(&g.beto, T0 + 2, &post.id, "like"))
        .await
        .unwrap();
    assert_eq!(feed(&g).await["posts"], info(1));

    // Ni el que hay ahora se puede leer por su identificador.
    let now = react(&g.ana, T0, &post.id, "like");
    let now = g.send(&now).await.unwrap();
    for id in [like, now] {
        assert_eq!(
            g.status(&format!("/v1/events/{id}")).await,
            StatusCode::NOT_FOUND
        );
    }
}

#[sqlx::test]
async fn deleting_a_post_takes_its_likes(pool: PgPool) {
    let g = Gateway::new(pool).await;
    let post = g.say(&g.ana, T0, "hola", None).await;
    let like = react(&g.beto, T0, &post.id, "like");
    g.send(&like).await.unwrap();
    g.delete(&g.ana, &post.id).await;
    assert_eq!(
        g.count("SELECT count(*) FROM events WHERE kind = 'reaction.set'")
            .await,
        0
    );
    let gone = refused(StatusCode::BAD_REQUEST, "E_TARGET_UNKNOWN");
    assert_eq!(g.send(&like).await, gone);
    assert_eq!(
        g.send(&react(&g.beto, T0, &"0".repeat(64), "like")).await,
        gone
    );
}

/// Contadores y autores de una conversación y del feed.
#[sqlx::test]
async fn posts_come_with_their_counts_and_authors(pool: PgPool) {
    let g = Gateway::new(pool).await;
    let ana = profile(&g.ana, T0, "Ana", None);
    g.send(&ana).await.unwrap();
    let root = g.say(&g.ana, T0, "raíz", None).await;
    let reply = g
        .say(&g.beto, T0 + 1, "sí", Some((&root.id, &root.id)))
        .await;
    g.say(&g.ana, T0 + 2, "ya", Some((&reply.id, &root.id)))
        .await;
    // Republicar dos veces cuenta una.
    for at in [T0, T0 + 1] {
        g.send(&about(&g.beto, "post.repost", at, &root.id))
            .await
            .unwrap();
    }
    let page = feed(&g).await;
    assert_eq!(
        page["posts"],
        json!([{ "id": root.id, "level": 2, "replies": 1, "reposts": 1, "likes": 0 }])
    );
    assert_eq!(page["authors"], json!([ana]));

    let beto = profile(&g.beto, T0, "Beto Beltrán", None);
    g.send(&beto).await.unwrap();
    let page = g.thread(&root.id).await;
    assert_eq!(page["posts"].as_array().unwrap().len(), 3);
    assert_eq!(page["authors"], json!([ana, beto]));
}

#[sqlx::test]
async fn the_following_feed_has_posts_and_reposts_but_no_replies(pool: PgPool) {
    let g = Gateway::new(pool).await;
    let empty = json!({ "events": [], "reposted": [], "posts": [], "authors": [] });
    let (_, page) = g.get_as(&g.beto, "/v1/feed/following").await;
    assert_eq!(common::without_proofs(page), empty);

    let mine = g.say(&g.beto, T0, "de beto", None).await;
    let first = g.say(&g.ana, T0 + 1, "uno", None).await;
    let repost = about(&g.ana, "post.repost", T0 + 2, &mine.id);
    g.send(&repost).await.unwrap();
    g.say(&g.ana, T0 + 3, "respuesta", Some((&mine.id, &mine.id)))
        .await;
    let last = g.say(&g.ana, T0 + 4, "dos", None).await;
    g.send(&follow(&g.beto, T0, g.ana.account, true))
        .await
        .unwrap();

    let (status, page) = g.get_as(&g.beto, "/v1/feed/following").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["events"], json!([last.raw, repost, first.raw]));
    assert_eq!(page["reposted"], json!([mine.raw]));
    assert_eq!(page["posts"].as_array().unwrap().len(), 3);
    // Lo mismo se ve en su perfil.
    let uri = format!("/v1/accounts/{}/events", hex_of(&g.ana));
    assert_eq!(g.get(&uri).await.1, page);

    // De a una, sin huecos ni repetidos.
    let (mut seen, mut next) = (Vec::new(), String::new());
    loop {
        let (_, page) = g.get(&format!("{uri}?limit=1{next}")).await;
        seen.extend(page["events"].as_array().unwrap().clone());
        match page["next"].as_str() {
            Some(cursor) => next = format!("&cursor={cursor}"),
            None => break,
        }
    }
    assert_eq!(json!(seen), page["events"]);

    // Al borrar la original se va también lo republicado.
    g.delete(&g.beto, &mine.id).await;
    let (_, page) = g.get_as(&g.beto, "/v1/feed/following").await;
    assert_eq!(page["events"], json!([last.raw, first.raw]));
    assert_eq!(page["reposted"], json!([]));

    g.send(&follow(&g.beto, T0 + 1, g.ana.account, false))
        .await
        .unwrap();
    let (_, page) = g.get_as(&g.beto, "/v1/feed/following").await;
    assert_eq!(common::without_proofs(page), empty);
}

/// A quién se sigue y qué gusta solo lo lee su dueño.
#[sqlx::test]
async fn only_the_owner_reads_whom_they_follow_and_what_they_like(pool: PgPool) {
    let g = Gateway::new(pool).await;
    let post = g.say(&g.ana, T0, "hola", None).await;
    let id = g
        .send(&follow(&g.beto, T0, g.ana.account, true))
        .await
        .unwrap();
    g.send(&react(&g.beto, T0, &post.id, "like")).await.unwrap();
    let repost = about(&g.beto, "post.repost", T0, &post.id);
    let repost = g.send(&repost).await.unwrap();
    // Seguirse a sí misma no suma.
    g.send(&follow(&g.ana, T0, g.ana.account, true))
        .await
        .unwrap();

    let following = json!({ "accounts": [hex_of(&g.ana)] });
    assert_eq!(g.get_as(&g.beto, "/v1/following").await.1, following);
    let mine = json!({ "likes": [post.id], "reposts": [{ "id": repost, "target": post.id }] });
    assert_eq!(g.get_as(&g.beto, "/v1/mine").await.1, mine);
    // Ana solo ve lo suyo.
    assert_eq!(
        g.get_as(&g.ana, "/v1/following").await.1,
        json!({ "accounts": [] })
    );
    let none = json!({ "likes": [], "reposts": [] });
    assert_eq!(g.get_as(&g.ana, "/v1/mine").await.1, none);

    // Los demás ven cuántos, no quiénes.
    assert_eq!(account(&g, &g.ana).await["followers"], 1);
    assert_eq!(
        g.status(&format!("/v1/events/{id}")).await,
        StatusCode::NOT_FOUND
    );

    // El permiso de una lectura no abre otra.
    for (uri, purpose, other) in [
        ("/v1/following", "read_following", "read_mine"),
        (
            "/v1/feed/following",
            "read_following_feed",
            "read_following",
        ),
        ("/v1/mine", "read_mine", "read_following_feed"),
    ] {
        let (status, body) = g.get(uri).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{uri}");
        assert_eq!(body["error"]["code"], "E_AUTH_INVALID");
        for (permission, code) in [
            (permission(&g.beto, "media_upload", T0), "E_AUTH_INVALID"),
            (permission(&g.beto, other, T0), "E_AUTH_INVALID"),
            (permission(&g.beto, purpose, T0 - 61), "E_CLOCK_SKEW"),
            (follow(&g.beto, T0, g.ana.account, true), "E_AUTH_INVALID"),
        ] {
            let (_, body) = g.get_with(&permission, uri).await;
            assert_eq!(body["error"]["code"], code, "{uri}");
        }
    }
}

#[sqlx::test]
async fn there_is_a_limit_to_how_many_can_be_followed(pool: PgPool) {
    let g = Gateway::new(pool).await;
    // Un evento por cada seguido, como si ya los hubiera enviado.
    sqlx::query(
        "WITH new AS (
           INSERT INTO events (id, account, signer, kind, created_at, raw)
           SELECT sha256(int4send(n)), $1, $1, 'follow.set', 0, 'x'
           FROM generate_series(1, $2::int) n RETURNING id
         )
         INSERT INTO follows (follower, followee, event_id, following, since)
         SELECT $1, id, id, true, 0 FROM new",
    )
    .bind(&g.ana.account[..])
    .bind(i32::try_from(social_gateway::store::MAX_FOLLOWED).unwrap())
    .execute(&g.pool)
    .await
    .unwrap();
    let full = refused(StatusCode::BAD_REQUEST, "E_FOLLOW_LIMIT");
    assert_eq!(
        g.send(&follow(&g.ana, T0, g.beto.account, true)).await,
        full
    );
    let one: Vec<u8> = sqlx::query_scalar("SELECT followee FROM follows LIMIT 1")
        .fetch_one(&g.pool)
        .await
        .unwrap();
    let one = one.try_into().unwrap();
    g.send(&follow(&g.ana, T0, one, false)).await.unwrap();
    g.send(&follow(&g.ana, T0, g.beto.account, true))
        .await
        .unwrap();
}

#[sqlx::test]
async fn an_account_lists_its_device_permissions(pool: PgPool) {
    let g = Gateway::new(pool).await;
    let root = test_key(200);
    let grant = |at: i64| {
        let device = hex::encode(test_key(202).verifying_key().to_bytes());
        let fields = [
            ("device", Json::from(device.as_str())),
            ("caps", Json::Array(vec![Json::from("post.create")])),
            ("expires_at", Json::Int(T0 + 86_400)),
            ("label", Json::from("prueba")),
        ];
        let event = social_core::UnsignedEvent {
            account: g.beto.account,
            signer: g.beto.account,
            created_at: at,
            kind: "device.grant".to_owned(),
            tags: Vec::new(),
            content: content(&fields),
        };
        String::from_utf8(event.sign(&root).unwrap().to_canonical_vec()).unwrap()
    };
    let (one, two) = (grant(T0), grant(T0 + 1));
    g.send(&one).await.unwrap();
    g.send(&two).await.unwrap();
    g.say(&g.beto, T0, "hola", None).await;
    let uri = format!("/v1/accounts/{}/devices", hex_of(&g.beto));
    assert_eq!(g.get(&uri).await.1, json!({ "events": [two, one] }));
}

#[sqlx::test]
async fn unknown_accounts_and_bad_queries(pool: PgPool) {
    let g = Gateway::new(pool).await;
    for bad in ["nada", &"0".repeat(63)] {
        for rest in ["", "/events", "/devices"] {
            assert_eq!(
                g.status(&format!("/v1/accounts/{bad}{rest}")).await,
                StatusCode::NOT_FOUND
            );
        }
    }
    let uri = format!("/v1/accounts/{}/events", hex_of(&g.ana));
    for query in ["limit=0", "limit=51", "limit=MARCA", "cursor=MARCA"] {
        let (status, body) = g.get(&format!("{uri}?{query}")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}");
        assert!(!body.to_string().contains("MARCA"));
    }

    // Sin la lista no se dice que una cuenta no tiene nivel.
    let mut offline = g;
    offline.state = offline.state.clone().with_levels(None);
    let (status, body) = offline
        .get(&format!("/v1/accounts/{}", hex_of(&offline.ana)))
        .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["error"]["code"], "E_LEVEL_UNAVAILABLE");
}

/// Quien no tiene nivel ni ha escrito nada no es una cuenta.
#[sqlx::test]
async fn a_key_nobody_uses_is_not_an_account(pool: PgPool) {
    let mut g = Gateway::new(pool).await;
    let list = common::list_service(common::THEIRS, |_, _| 0).await;
    g.state = g.state.clone().with_levels(Some(list));
    let uri = format!("/v1/accounts/{}", hex_of(&g.ana));
    assert_eq!(g.status(&uri).await, StatusCode::NOT_FOUND);
    // Con algo publicado sí, aunque su nivel haya vencido.
    let raw = device_post(g.ana.account, &g.ana.device, T0);
    sqlx::query(
        "INSERT INTO events (id, account, signer, kind, created_at, raw)
         VALUES (sha256('a'), $1, $1, 'post.create', 0, $2)",
    )
    .bind(&g.ana.account[..])
    .bind(raw)
    .execute(&g.pool)
    .await
    .unwrap();
    let (_, body) = g.get(&uri).await;
    assert_eq!(
        (&body["followers"], &body["level"]),
        (&0.into(), &Value::Null)
    );
}

/// Dos cambios a la vez no dejan dos eventos ni un resultado viejo.
#[sqlx::test]
async fn changes_at_once_leave_only_the_newest(pool: PgPool) {
    let g = Gateway::new(pool).await;
    let all: Vec<String> = (0..6)
        .map(|n| profile(&g.ana, T0 + n, &format!("Ana {n}"), None))
        .collect();
    let sent = tokio::join!(
        g.send(&all[3]),
        g.send(&all[5]),
        g.send(&all[0]),
        g.send(&all[4]),
        g.send(&all[1]),
        g.send(&all[2])
    );
    for one in [sent.0, sent.1, sent.2, sent.3, sent.4, sent.5] {
        one.unwrap();
    }
    assert_eq!(account(&g, &g.ana).await["profile"], json!(all[5]));
    assert_eq!(g.count("SELECT count(*) FROM events").await, 1);
}
