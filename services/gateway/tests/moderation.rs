//! Reportes y moderación (F1-T15, ADR-060).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::collections::BTreeMap;
use std::io::Cursor;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use image::{DynamicImage, ImageFormat, RgbImage};
use serde_json::{Value, json};
use social_core::vectors::{T0, ZONE};
use social_core::{Json, UnsignedEvent};
use social_crypto::SigningKey;
use social_gateway::media::{self, Media};
use social_gateway::store::SUSPENSION_SECS;
use social_gateway::{Keys, app};
use social_media::Digest;
use sqlx::PgPool;
use tower::ServiceExt;

use common::test_key;
use common::world::{
    Author, DAY, Gateway, Post, about, permission, permission_for, refused, say, sign,
};

/// Una pasarela con un operador: su llave raíz, y el dispositivo con el que lee.
struct World {
    g: Gateway,
    root: SigningKey,
    reader: Author,
}

impl World {
    async fn new(pool: PgPool) -> Self {
        let mut g = Gateway::new(pool).await;
        let root = test_key(210);
        let reader = Author {
            account: root.verifying_key().to_bytes(),
            device: test_key(211),
        };
        g.state.keys = Arc::new(Keys {
            registry: Vec::new(),
            operator: vec![reader.account],
        });
        let world = Self { g, root, reader };
        // El operador autoriza su navegador como cualquiera, pero sin tener nivel.
        let device = hex::encode(world.reader.device.verifying_key().to_bytes());
        let grant = world.by_root(
            "device.grant",
            T0 - 1,
            &[
                ("device", device.into()),
                ("caps", Json::Array(vec!["auth.request".into()])),
                ("expires_at", Json::Int(T0 + DAY)),
                ("label", "Portátil".into()),
            ],
        );
        world.without_levels().send(&grant).await.unwrap();
        world
    }

    /// Lo mismo, sin poder consultar ningún nivel.
    fn without_levels(&self) -> Gateway {
        let author = |who: &Author, n| Author {
            account: who.account,
            device: test_key(n),
        };
        Gateway {
            pool: self.g.pool.clone(),
            state: self.g.state.clone().with_levels(None),
            ana: author(&self.g.ana, 1),
            beto: author(&self.g.beto, 1),
        }
    }

    fn by_root(&self, kind: &str, at: i64, content: &[(&str, Json)]) -> String {
        let event = UnsignedEvent {
            account: self.reader.account,
            signer: self.reader.account,
            created_at: at,
            kind: kind.to_owned(),
            tags: Vec::new(),
            content: fields(content),
        };
        String::from_utf8(event.sign(&self.root).unwrap().to_canonical_vec()).unwrap()
    }

    fn action(&self, at: i64, action: &str, target: &str) -> String {
        let content = [
            ("target", target.into()),
            ("action", action.into()),
            ("reason_code", "scam".into()),
        ];
        self.by_root("mod.action", at, &content)
    }

    async fn act(&self, at: i64, action: &str, target: &str) -> Post {
        let raw = self.action(at, action, target);
        let id = self.without_levels().send(&raw).await.expect(action);
        Post { id, raw }
    }

    async fn reports(&self) -> Value {
        let permission = permission(&self.reader, "read_reports", T0);
        let g = self.without_levels();
        let (status, body) = g.get_with(&permission, "/v1/moderation/reports").await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body
    }

    async fn in_force(&self, query: &str) -> Value {
        let permission = permission(&self.reader, "read_moderation", T0);
        let uri = format!("/v1/moderation/actions{query}");
        let (status, body) = self.g.get_with(&permission, &uri).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body
    }

    async fn dismiss(&self, permission: &str, target: &str) -> StatusCode {
        let req = Request::delete(format!("/v1/moderation/reports/{target}"))
            .header("authorization", format!("Social {permission}"))
            .body(Body::empty())
            .unwrap();
        let res = app(self.g.state.clone()).oneshot(req).await.unwrap();
        res.status()
    }

    /// Lo que se lee en la ciudad.
    async fn feed(&self) -> Vec<String> {
        let (_, page) = self.g.get("/v1/feed?zone=z_city").await;
        serde_json::from_value(page["events"].clone()).unwrap()
    }

    async fn account(&self, who: &Author) -> Value {
        self.g.get(&format!("/v1/accounts/{}", key(who))).await.1
    }
}

fn fields(content: &[(&str, Json)]) -> BTreeMap<String, Json> {
    content
        .iter()
        .map(|(k, v)| ((*k).to_owned(), v.clone()))
        .collect()
}

fn key(who: &Author) -> String {
    hex::encode(who.account)
}

fn report(who: &Author, at: i64, target: &str, reason: &str, note: Option<&str>) -> String {
    let mut content = vec![("target", target.into()), ("reason", reason.into())];
    content.extend(note.map(|note| ("note", note.into())));
    sign(who, "report.create", at, fields(&content))
}

fn like(who: &Author, at: i64, target: &str, value: &str) -> String {
    let content = [("target", target.into()), ("value", value.into())];
    sign(who, "reaction.set", at, fields(&content))
}

fn profile(who: &Author, at: i64, name: &str) -> String {
    sign(who, "account.profile", at, fields(&[("name", name.into())]))
}

const UNKNOWN: (StatusCode, &str) = (StatusCode::BAD_REQUEST, "E_TARGET_UNKNOWN");
const SUSPENDED: (StatusCode, &str) = (StatusCode::FORBIDDEN, "E_ACCOUNT_SUSPENDED");

#[sqlx::test]
async fn an_operator_reads_what_is_reported_but_not_by_whom(pool: PgPool) {
    let w = World::new(pool).await;
    let g = &w.g;
    let post = g.say(&g.ana, T0, "vendo duendes", None).await;
    let name = profile(&g.ana, T0, "Ana");
    g.send(&name).await.unwrap();
    for raw in [
        report(&g.beto, T0 - 5, &key(&g.ana), "impersonation", None),
        // Vale el último de cada persona.
        report(&g.beto, T0, &post.id, "spam", Some("vieja")),
        report(&g.beto, T0 + 1, &post.id, "scam", Some("pide plata")),
        report(&g.ana, T0 + 2, &post.id, "other", None),
    ] {
        g.send(&raw).await.unwrap();
    }
    let reports = w.reports().await;
    assert_eq!(
        reports,
        json!({ "waiting": 2, "items": [
            {
                "target": post.id, "post": post.raw, "profile": name, "people": 2,
                "reasons": { "other": 1, "scam": 1 }, "notes": ["pide plata"], "since": T0 + 1,
            },
            {
                "target": key(&g.ana), "profile": name, "people": 1,
                "reasons": { "impersonation": 1 }, "notes": [], "since": T0 - 5,
            },
        ]})
    );
    assert!(!reports.to_string().contains(&key(&g.beto)));
    // Del que se cambió no queda nada.
    let kept = "SELECT count(*) FROM events WHERE kind = 'report.create'";
    assert_eq!(g.count(kept).await, 3);

    let nobody = report(&g.beto, T0, &"0".repeat(64), "spam", None);
    assert_eq!(g.send(&nobody).await, refused(UNKNOWN.0, UNKNOWN.1));
}

#[sqlx::test]
async fn only_an_operator_moderates(pool: PgPool) {
    let w = World::new(pool).await;
    let g = &w.g;
    let post = g.say(&g.ana, T0, "hola", None).await;
    // Ni el dispositivo del operador ni otra cuenta firman una acción.
    let content = fields(&[
        ("target", post.id.as_str().into()),
        ("action", "hide".into()),
        ("reason_code", "spam".into()),
    ]);
    for who in [&w.reader, &g.ana] {
        let raw = sign(who, "mod.action", T0, content.clone());
        let not_allowed = refused(StatusCode::BAD_REQUEST, "E_SIGNER_ROLE");
        assert_eq!(g.send(&raw).await, not_allowed);
    }
    // Ni el operador publica: no tiene nivel.
    let (status, code) = g.send(&say(&w.reader, T0, "hola", None)).await.unwrap_err();
    assert_eq!(status, StatusCode::BAD_REQUEST, "{code}");

    for (path, purpose) in [
        ("/v1/moderation/reports", "read_reports"),
        ("/v1/moderation/actions", "read_moderation"),
    ] {
        for (who, purpose) in [(&g.ana, purpose), (&w.reader, "read_mine")] {
            let (status, body) = g.get_with(&permission(who, purpose, T0), path).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{path}");
            assert_eq!(body["error"]["code"], "E_AUTH_INVALID");
        }
        assert_eq!(g.get(path).await.0, StatusCode::UNAUTHORIZED);
    }
}

#[sqlx::test]
async fn dismissing_deletes_the_reports_and_nothing_else(pool: PgPool) {
    let w = World::new(pool).await;
    let g = &w.g;
    let post = g.say(&g.ana, T0, "hola", None).await;
    g.send(&report(&g.beto, T0, &post.id, "spam", None))
        .await
        .unwrap();
    let allow = |who, target: &str| permission_for(who, "dismiss_reports", target, T0);
    let by_root = |purpose: &str, target: &str| {
        let content = [("purpose", purpose.into()), ("nonce", target.into())];
        w.by_root("auth.request", T0, &content)
    };
    // Ni otra cuenta, ni un dispositivo de quien modera, ni un permiso para otra cosa.
    for wrong in [
        allow(&g.ana, &post.id),
        allow(&w.reader, &post.id),
        by_root("dismiss_reports", &"0".repeat(64)),
        by_root("read_reports", &post.id),
    ] {
        assert_eq!(w.dismiss(&wrong, &post.id).await, StatusCode::UNAUTHORIZED);
    }
    assert_eq!(w.reports().await["waiting"], 1);

    let allowed = by_root("dismiss_reports", &post.id);
    for _ in 0..2 {
        assert_eq!(w.dismiss(&allowed, &post.id).await, StatusCode::NO_CONTENT);
    }
    assert_eq!(w.reports().await, json!({ "waiting": 0, "items": [] }));
    let kept = "SELECT count(*) FROM events WHERE kind = 'report.create'";
    assert_eq!(g.count(kept).await, 0);
    assert_eq!(w.feed().await, [post.raw]);
}

/// Lo oculto no sale en ningún sitio, y en su hueco se lee quién lo ocultó y por qué.
#[sqlx::test]
async fn a_hidden_post_disappears_everywhere_until_it_is_restored(pool: PgPool) {
    let w = World::new(pool).await;
    let g = &w.g;
    let root = g.say(&g.ana, T0, "raíz", None).await;
    let bad = g
        .say(&g.beto, T0 + 1, "mala", Some((&root.id, &root.id)))
        .await;
    let answer = g
        .say(&g.ana, T0 + 2, "respuesta", Some((&bad.id, &root.id)))
        .await;
    let top = g.say(&g.beto, T0 + 3, "otra", None).await;
    let repost = about(&g.ana, "post.repost", T0 + 4, &top.id);
    g.send(&repost).await.unwrap();
    g.send(&report(&g.ana, T0, &bad.id, "spam", None))
        .await
        .unwrap();

    let first = w.act(T0 + 5, "hide", &bad.id).await;
    let second = w.act(T0 + 6, "hide", &top.id).await;
    assert_eq!(w.reports().await["waiting"], 0);

    let thread = g.thread(&root.id).await;
    assert_eq!(thread["replies"], json!([answer.raw]));
    assert_eq!(thread["moderated"], json!([first.raw]));
    assert_eq!(thread["deleted"], json!([]));
    assert_eq!(thread["posts"].as_array().unwrap().len(), 2);
    let of_root = |thread: &Value| {
        let posts = thread["posts"].as_array().unwrap().clone();
        posts.into_iter().find(|p| p["id"] == root.id).unwrap()
    };
    assert_eq!(of_root(&thread)["replies"], 0);
    // Quien llega con el enlace también lo lee.
    let thread = g.thread(&top.id).await;
    assert_eq!(thread["path"], json!([]));
    assert_eq!(thread["moderated"], json!([second.raw]));

    assert_eq!(w.feed().await, std::slice::from_ref(&root.raw));
    let uri = format!("/v1/accounts/{}/events", key(&g.ana));
    assert_eq!(g.get(&uri).await.1["events"], json!([root.raw]));
    let uri = format!("/v1/accounts/{}/events", key(&g.beto));
    assert_eq!(g.get(&uri).await.1["events"], json!([]));
    let uri = format!("/v1/events/{}", top.id);
    assert_eq!(g.status(&uri).await, StatusCode::NOT_FOUND);
    // La acción sí la puede leer cualquiera.
    let action = format!("/v1/events/{}", second.id);
    assert_eq!(g.status(&action).await, StatusCode::OK);
    for raw in [
        say(&g.ana, T0, "¿y?", Some((&top.id, &top.id))),
        about(&g.ana, "post.repost", T0, &top.id),
        like(&g.ana, T0, &top.id, "like"),
        report(&g.ana, T0, &top.id, "spam", None),
    ] {
        assert_eq!(g.send(&raw).await, refused(UNKNOWN.0, UNKNOWN.1));
    }

    assert_eq!(
        w.in_force("").await,
        json!({ "actions": [
            { "action": second.raw, "post": top.raw },
            { "action": first.raw, "post": bad.raw },
        ]})
    );
    let page = w.in_force("?limit=1").await;
    let next = page["next"].as_str().unwrap();
    let page = w.in_force(&format!("?limit=1&cursor={next}")).await;
    assert_eq!(
        page,
        json!({ "actions": [{ "action": first.raw, "post": bad.raw }] })
    );

    w.act(T0 + 7, "restore", &top.id).await;
    w.act(T0 + 7, "restore", &bad.id).await;
    assert_eq!(w.in_force("").await, json!({ "actions": [] }));
    assert_eq!(w.feed().await, [top.raw.clone(), root.raw.clone()]);
    let thread = g.thread(&root.id).await;
    assert_eq!(thread["replies"], json!([bad.raw, answer.raw]));
    assert_eq!(thread["moderated"], json!([]));
    assert_eq!(of_root(&thread)["replies"], 1);
}

/// Una acción más vieja que llega tarde no deshace la más nueva.
#[sqlx::test]
async fn the_newest_action_wins_whatever_the_order(pool: PgPool) {
    let w = World::new(pool).await;
    let post = w.g.say(&w.g.ana, T0, "hola", None).await;
    let nothing = w.action(T0, "restore", &post.id);
    assert_eq!(w.g.send(&nothing).await, refused(UNKNOWN.0, UNKNOWN.1));
    w.act(T0 + 1, "hide", &post.id).await;
    w.act(T0 + 9, "restore", &post.id).await;
    w.act(T0 + 5, "hide", &post.id).await;
    assert_eq!(w.feed().await, [post.raw]);
}

#[sqlx::test]
async fn the_author_may_delete_what_is_hidden(pool: PgPool) {
    let w = World::new(pool).await;
    let g = &w.g;
    let post = g.say(&g.ana, T0, "hola", None).await;
    w.act(T0, "hide", &post.id).await;
    let gone = g.delete(&g.ana, &post.id).await;
    let thread = g.thread(&post.id).await;
    assert_eq!(thread["deleted"], json!([gone.raw]));
    assert_eq!(thread["moderated"], json!([]));
    assert_eq!(w.in_force("").await, json!({ "actions": [] }));
    let restore = w.action(T0 + 1, "restore", &post.id);
    assert_eq!(g.send(&restore).await, refused(UNKNOWN.0, UNKNOWN.1));
}

#[sqlx::test]
async fn a_removed_post_loses_its_content_for_good(pool: PgPool) {
    let w = World::new(pool).await;
    let g = &w.g;
    let post = g.say(&g.ana, T0, "MARCA", None).await;
    let answer = g
        .say(&g.beto, T0, "respuesta", Some((&post.id, &post.id)))
        .await;
    for raw in [
        like(&g.beto, T0, &post.id, "like"),
        report(&g.beto, T0, &post.id, "scam", None),
    ] {
        g.send(&raw).await.unwrap();
    }
    w.act(T0, "hide", &post.id).await;
    let action = w.act(T0 + 1, "remove", &post.id).await;

    let thread = g.thread(&post.id).await;
    assert_eq!(thread["replies"], json!([answer.raw]));
    assert_eq!(thread["moderated"], json!([action.raw]));
    assert_eq!(thread["deleted"], json!([]));
    assert_eq!(w.feed().await, [""; 0]);
    let left = "SELECT count(*) FROM events
                WHERE position('MARCA'::bytea in raw) > 0
                   OR kind IN ('reaction.set', 'report.create')";
    assert_eq!(g.count(left).await, 0);
    // Ni se deshace, ni lo borra su autor, ni se vuelve a subir.
    for raw in [
        w.action(T0 + 2, "restore", &post.id),
        w.action(T0 + 2, "hide", &post.id),
        about(&g.ana, "post.delete", T0 + 2, &post.id),
    ] {
        assert_eq!(g.send(&raw).await, refused(UNKNOWN.0, UNKNOWN.1));
    }
    g.send(&post.raw).await.unwrap();
    assert_eq!(w.feed().await, [""; 0]);
}

#[sqlx::test]
async fn an_offensive_profile_can_be_removed(pool: PgPool) {
    let w = World::new(pool).await;
    let g = &w.g;
    let bad = profile(&g.ana, T0, "MARCA");
    let id = g.send(&bad).await.unwrap();
    let hide = w.action(T0, "hide", &id);
    assert_eq!(g.send(&hide).await, refused(UNKNOWN.0, UNKNOWN.1));
    w.act(T0, "remove", &id).await;
    g.send(&bad).await.unwrap();
    assert!(w.account(&g.ana).await.get("profile").is_none());
    let good = profile(&g.ana, T0 + 1, "Ana");
    g.send(&good).await.unwrap();
    assert_eq!(w.account(&g.ana).await["profile"], good);
}

/// Suspender impide decir algo nuevo. Lo ya publicado sigue a la vista.
#[sqlx::test]
async fn a_suspended_account_cannot_speak_but_what_it_said_stays(pool: PgPool) {
    let w = World::new(pool).await;
    let g = &w.g;
    let post = g.say(&g.ana, T0, "hola", None).await;
    let other = g.say(&g.beto, T0, "otra", None).await;
    g.send(&like(&g.ana, T0, &other.id, "like")).await.unwrap();
    let nobody = w.action(T0, "suspend", &"0".repeat(64));
    assert_eq!(g.send(&nobody).await, refused(UNKNOWN.0, UNKNOWN.1));
    let action = w.act(T0, "suspend", &key(&g.ana)).await;

    let speech = [
        say(&g.ana, T0 + 1, "más", None),
        say(&g.ana, T0 + 1, "sí", Some((&other.id, &other.id))),
        about(&g.ana, "post.repost", T0 + 1, &other.id),
        like(&g.ana, T0 + 1, &other.id, "like"),
        profile(&g.ana, T0 + 1, "Ana"),
    ];
    for raw in &speech {
        assert_eq!(g.send(raw).await, refused(SUSPENDED.0, SUSPENDED.1));
    }
    assert_eq!(w.feed().await.len(), 2);
    assert_eq!(w.account(&g.ana).await["suspended"], action.raw);
    assert_eq!(
        w.in_force("").await,
        json!({ "actions": [{ "action": action.raw }] })
    );
    // Lo suyo lo sigue controlando.
    for raw in [
        like(&g.ana, T0 + 2, &other.id, ""),
        report(&g.ana, T0 + 2, &other.id, "spam", None),
        about(&g.ana, "post.delete", T0 + 2, &post.id),
    ] {
        g.send(&raw).await.unwrap();
    }

    w.act(T0 + 3, "restore", &key(&g.ana)).await;
    assert!(w.account(&g.ana).await.get("suspended").is_none());
    for raw in &speech {
        g.send(raw).await.unwrap();
    }
}

#[sqlx::test]
async fn a_suspension_ends_by_itself(pool: PgPool) {
    let w = World::new(pool).await;
    let g = &w.g;
    g.say(&g.ana, T0, "hola", None).await;
    w.act(T0, "suspend", &key(&g.ana)).await;
    // El permiso de Ana dura un día: la suspensión se acerca a su final, no al revés.
    sqlx::query("UPDATE moderation SET until = until - $1")
        .bind(SUSPENSION_SECS - 2)
        .execute(&g.pool)
        .await
        .unwrap();
    let last = say(&g.ana, T0 + 1, "todavía no", None);
    assert_eq!(g.send(&last).await, refused(SUSPENDED.0, SUSPENDED.1));
    g.say(&g.ana, T0 + 2, "ya", None).await;
}

#[sqlx::test]
async fn a_blocked_image_is_not_served_nor_uploaded_again(pool: PgPool) {
    let mut w = World::new(pool).await;
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("moderation");
    let _ = std::fs::remove_dir_all(&dir);
    media::check_dir(&dir).await.unwrap();
    let folder = Media::new(dir, env!("CARGO_BIN_EXE_social-gateway").into());
    w.g.state = w.g.state.clone().with_media(Some(folder));
    let g = &w.g;
    let mut image = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(RgbImage::new(4, 4))
        .write_to(&mut image, ImageFormat::Png)
        .unwrap();
    let image = social_media::clean(&image.into_inner()).unwrap();
    let image: Vec<u8> = image.bytes;
    let digest = hex::encode(Digest::of(&image).as_bytes());
    let cid = Digest::of(&image).cid();
    let uri = format!("/v1/media/{cid}");
    let upload = async |who: &Author| {
        let permission = permission_for(who, "media_upload", &digest, T0);
        let req = Request::put(&uri)
            .header("authorization", format!("Social {permission}"))
            .body(Body::from(image.clone()))
            .unwrap();
        let res = app(g.state.clone()).oneshot(req).await.unwrap();
        let status = res.status();
        let body = res.into_body().collect().await.unwrap().to_bytes();
        let body: Value = serde_json::from_slice(&body).unwrap_or_default();
        (status, body["error"]["code"].as_str().map(str::to_owned))
    };
    let with_image = |who: &Author, at| {
        let zone = [("id", ZONE), ("mode", "home")];
        let zone = zone.map(|(k, v)| (k.to_owned(), Json::from(v)));
        let content = [
            ("text", "foto".into()),
            ("lang", "es".into()),
            ("zone", Json::Object(zone.into())),
            ("media", Json::Array(vec![cid.as_str().into()])),
        ];
        sign(who, "post.create", at, fields(&content))
    };
    let avatar = |at| {
        let content = [("name", "Ana".into()), ("avatar", cid.as_str().into())];
        sign(&g.ana, "account.profile", at, fields(&content))
    };

    assert_eq!(upload(&g.ana).await, (StatusCode::NO_CONTENT, None));
    let post = g.send(&with_image(&g.ana, T0)).await.unwrap();
    g.send(&avatar(T0)).await.unwrap();
    assert_eq!(g.status(&uri).await, StatusCode::OK);

    w.act(T0, "block_media", &digest).await;
    assert_eq!(g.status(&uri).await, StatusCode::NOT_FOUND);
    let code = "E_MEDIA_BLOCKED";
    let blocked = (StatusCode::FORBIDDEN, Some(code.to_owned()));
    assert_eq!(upload(&g.beto).await, blocked);
    for raw in [with_image(&g.beto, T0), avatar(T0 + 1)] {
        assert_eq!(g.send(&raw).await, refused(StatusCode::FORBIDDEN, code));
    }

    w.act(T0 + 1, "restore", &digest).await;
    assert_eq!(g.status(&uri).await, StatusCode::OK);

    // La de una publicación oculta tampoco se sirve, si nadie más la usa.
    g.send(&sign(
        &g.ana,
        "account.profile",
        T0 + 2,
        fields(&[("name", "Ana".into())]),
    ))
    .await
    .unwrap();
    w.act(T0 + 2, "hide", &post).await;
    assert_eq!(g.status(&uri).await, StatusCode::NOT_FOUND);

    w.act(T0 + 2, "suspend", &key(&g.ana)).await;
    let now = g.state.clone().with_clock(|| T0 + 30);
    let permission = permission_for(&g.ana, "media_upload", &digest, T0 + 30);
    let req = Request::put(&uri)
        .header("authorization", format!("Social {permission}"))
        .body(Body::from(image.clone()))
        .unwrap();
    let res = app(now).oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

/// Dos personas reportan mientras alguien oculta la publicación: lo que llegó antes se atiende con
/// ella, y lo demás se rechaza.
#[sqlx::test]
async fn acting_while_others_report_leaves_nothing_waiting(pool: PgPool) {
    let w = World::new(pool).await;
    let g = &w.g;
    for n in 0..8 {
        let post = g.say(&g.ana, T0 + n, "hola", None).await;
        let reports = [
            report(&g.beto, T0 + n, &post.id, "spam", None),
            report(&g.ana, T0 + n, &post.id, "spam", None),
        ];
        let hide = w.action(T0 + n, "hide", &post.id);
        let (_, _, hidden) = tokio::join!(g.send(&reports[0]), g.send(&reports[1]), g.send(&hide));
        hidden.unwrap();
    }
    for waiting in [
        "SELECT count(*) FROM reports",
        "SELECT count(*) FROM events WHERE kind = 'report.create'",
    ] {
        assert_eq!(g.count(waiting).await, 0, "{waiting}");
    }
    assert_eq!(w.feed().await, [""; 0]);
}
