//! Límites de frecuencia por cuenta y por dirección (F1-T14, ADR-063).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use social_core::list::next_mark;
use social_core::vectors::T0;
use social_core::{Json, UnsignedEvent};
use social_crypto::SigningKey;
use social_gateway::limits::{Action, Limiter, Limits};
use social_gateway::{AppState, Keys, app, serve};
use sqlx::PgPool;
use tower::ServiceExt;

use common::world::{DAY, Gateway, about, refused, say, sign};
use common::{THEIRS, http, list_service, post};

const HOUR: i64 = 3600;
/// Direcciones de documentación (RFC 5737 y RFC 3849): no son de nadie.
const SOMEONE: &str = "203.0.113.77";
const PROXY: &str = "127.0.0.1";

fn limits(text: &str) -> Limits {
    Limits::parse(text).expect("limits")
}

fn limited(g: &Gateway, text: &str) -> AppState {
    g.state
        .clone()
        .with_limiter(Limiter::new(limits(text), Vec::new()))
}

fn too_many() -> Result<String, (StatusCode, String)> {
    refused(StatusCode::TOO_MANY_REQUESTS, "E_RATE_LIMITED")
}

/// La misma pasarela, `secs` segundos después. Comparte lo contado.
fn later(g: &mut Gateway, secs: i64) {
    g.state = g.state.clone().with_clock(move || T0 + secs);
}

#[sqlx::test]
async fn posts_have_a_limit_per_hour_and_per_day(pool: PgPool) {
    let mut g = Gateway::new(pool).await;
    g.state = limited(&g, "posts_hour=2,posts_day=3");
    let first = g.say(&g.ana, T0, "1", None).await;
    // Responder y republicar gastan lo mismo que publicar.
    g.say(&g.ana, T0 + 1, "2", Some((&first.id, &first.id)))
        .await;
    let repost = about(&g.ana, "post.repost", T0 + 2, &first.id);
    assert_eq!(g.send(&repost).await, too_many());
    // No gasta lo de otra persona.
    g.say(&g.beto, T0, "de beto", None).await;
    // Borrar no tiene tope.
    g.delete(&g.ana, &first.id).await;

    later(&mut g, HOUR - 1);
    let raw = say(&g.ana, T0 + HOUR, "pronto", None);
    assert_eq!(g.send(&raw).await, too_many());
    later(&mut g, HOUR);
    g.send(&raw).await.expect("an hour later");
    // Cabe en la hora, pero ya no en el día.
    let raw = say(&g.ana, T0 + HOUR, "cuarta", None);
    assert_eq!(g.send(&raw).await, too_many());
    later(&mut g, DAY - 1);
    assert_eq!(
        g.send(&say(&g.ana, T0 + DAY - 1, "casi", None)).await,
        too_many()
    );
    later(&mut g, DAY);
    g.send(&say(&g.ana, T0 + DAY - 1, "otro día", None))
        .await
        .expect("a day later");
}

#[sqlx::test]
async fn level_one_posts_less(pool: PgPool) {
    let mut g = Gateway::new(pool).await;
    g.state = g
        .state
        .clone()
        .with_levels(Some(list_service(THEIRS, |_, _| 1).await));
    for n in 0..5 {
        g.say(&g.ana, T0 + n, "nivel 1", None).await;
    }
    let raw = say(&g.ana, T0 + 5, "sexta", None);
    assert_eq!(g.send(&raw).await, too_many());
}

#[sqlx::test]
async fn each_thing_has_its_own_limit(pool: PgPool) {
    let mut g = Gateway::new(pool).await;
    let posted = g.say(&g.beto, T0, "hola", None).await;
    g.state = limited(
        &g,
        "reactions_hour=1,follows_hour=1,reports_day=1,profiles_day=1",
    );
    let event = |kind: &str, at: i64, fields: &[(&str, social_core::Json)]| {
        let content = fields
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect();
        sign(&g.ana, kind, at, content)
    };
    let beto = hex::encode(g.beto.account);
    let make = |at: i64| {
        [
            event(
                "reaction.set",
                at,
                &[
                    ("target", posted.id.as_str().into()),
                    ("value", "like".into()),
                ],
            ),
            event(
                "follow.set",
                at,
                &[
                    ("target_account", beto.as_str().into()),
                    ("value", true.into()),
                ],
            ),
            event(
                "report.create",
                at,
                &[
                    ("target", posted.id.as_str().into()),
                    ("reason", "spam".into()),
                ],
            ),
            event("account.profile", at, &[("name", "Ana".into())]),
        ]
    };
    for raw in make(T0) {
        g.send(&raw).await.expect("the first one fits");
    }
    for raw in make(T0 + 1) {
        assert_eq!(g.send(&raw).await, too_many(), "{raw}");
    }
}

#[sqlx::test]
async fn only_what_is_stored_counts(pool: PgPool) {
    let mut g = Gateway::new(pool).await;
    g.state = limited(&g, "posts_hour=1");
    // Responder a algo que no está se rechaza, y no gasta nada.
    let nobody = "00".repeat(32);
    let lost = say(&g.ana, T0, "¿hola?", Some((&nobody, &nobody)));
    for _ in 0..3 {
        assert_eq!(
            g.send(&lost).await,
            refused(StatusCode::BAD_REQUEST, "E_TARGET_UNKNOWN")
        );
    }
    let only = g.say(&g.ana, T0, "la única", None).await;
    // Repetir lo guardado da lo mismo de siempre, también en el tope.
    assert_eq!(g.send(&only.raw).await, Ok(only.id));
    let (status, _) = post(&g.state, say(&g.ana, T0, "otra", None)).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
}

#[sqlx::test]
async fn many_at_once_do_not_get_past_the_limit(pool: PgPool) {
    let mut g = Gateway::new(pool).await;
    g.state = limited(&g, "posts_hour=3");
    let sent = (0..12).map(|n| {
        let raw = say(&g.ana, T0 + n, "a la vez", None);
        let state = g.state.clone();
        tokio::spawn(async move { post(&state, raw).await.0 })
    });
    let sent: Vec<_> = sent.collect();
    let mut stored = 0;
    for task in sent {
        stored += usize::from(task.await.unwrap() == StatusCode::CREATED);
    }
    assert_eq!(stored, 3);
    assert_eq!(g.count("SELECT count(*) FROM posts").await, 3);
}

#[sqlx::test]
async fn the_answer_says_how_long_to_wait(pool: PgPool) {
    let g = Gateway::new(pool).await;
    let state = limited(&g, "posts_hour=1").with_clock(|| T0 + 100);
    let send = |at| {
        let req = Request::post("/v1/events").body(Body::from(say(&g.ana, at, "hola", None)));
        app(state.clone().with_clock(move || at)).oneshot(req.unwrap())
    };
    assert_eq!(send(T0).await.unwrap().status(), StatusCode::CREATED);
    let refused = send(T0 + 600).await.unwrap();
    assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(refused.headers()["retry-after"], "3000");
}

/// Una pasarela de verdad por TCP.
struct Server {
    addr: SocketAddr,
    _stop: tokio::sync::oneshot::Sender<()>,
}

impl Server {
    async fn start(state: AppState) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        tokio::spawn(serve(
            listener,
            state,
            async {
                let _ = stopped.await;
            },
            Duration::from_secs(1),
        ));
        Self { addr, _stop: stop }
    }

    /// El estado de una petición, con esa cabecera `X-Forwarded-For`.
    async fn ask(&self, method: &str, from: Option<&str>) -> u16 {
        let header = from.map_or_else(String::new, |ip| format!("X-Forwarded-For: {ip}\r\n"));
        let request = format!(
            "{method} /v1/info HTTP/1.1\r\nHost: localhost\r\n{header}Connection: close\r\n\r\n"
        );
        let answer = http(self.addr, &request).await;
        answer.split(' ').nth(1).unwrap().parse().unwrap()
    }
}

fn proxied(limits_text: &str, proxies: &[&str]) -> AppState {
    let proxies: Vec<IpAddr> = proxies.iter().map(|ip| ip.parse().unwrap()).collect();
    common::offline_state()
        .with_limiter(Limiter::new(limits(limits_text), proxies))
        .with_clock(|| T0)
}

#[tokio::test]
async fn an_address_has_a_limit_per_minute() {
    let state = proxied("requests_minute=3,writes_minute=1", &[PROXY]);
    let server = Server::start(state.clone()).await;
    for _ in 0..3 {
        assert_eq!(server.ask("GET", Some(SOMEONE)).await, 200);
    }
    assert_eq!(server.ask("GET", Some(SOMEONE)).await, 429);
    // Otra persona no lo nota. Y escribir tiene un tope menor.
    let other = Some("203.0.113.78");
    assert_eq!(server.ask("POST", other).await, 405);
    assert_eq!(server.ask("POST", other).await, 429);
    // Al minuto siguiente se empieza de cero.
    let server = Server::start(state.with_clock(|| T0 + 60)).await;
    assert_eq!(server.ask("GET", Some(SOMEONE)).await, 200);
}

#[tokio::test]
async fn a_client_cannot_pick_its_address() {
    let server = Server::start(proxied("requests_minute=1", &[PROXY, "198.51.100.1"])).await;
    // Cuenta lo que añadió el último intermediario de confianza, no lo inventado a su izquierda.
    let through = |made_up: &str| format!("{made_up}, {SOMEONE}, 198.51.100.1");
    assert_eq!(server.ask("GET", Some(&through("192.0.2.1"))).await, 200);
    assert_eq!(server.ask("GET", Some(&through("192.0.2.2"))).await, 429);
    // Y no se le gasta a quien no hizo nada.
    assert_eq!(server.ask("GET", Some("192.0.2.1")).await, 200);
    // Una casa con IPv6 tiene muchísimas direcciones, y cuenta como una.
    assert_eq!(server.ask("GET", Some("2001:db8:0:1::1")).await, 200);
    assert_eq!(server.ask("GET", Some("2001:db8:0:1::2")).await, 429);
    assert_eq!(server.ask("GET", Some("2001:db8:0:2::1")).await, 200);
}

#[tokio::test]
async fn without_a_trusted_proxy_the_header_is_ignored() {
    let server = Server::start(proxied("requests_minute=1", &[])).await;
    // Desde este mismo equipo no se sabe de quién es, así que no hay tope.
    for _ in 0..3 {
        assert_eq!(server.ask("GET", Some(SOMEONE)).await, 200);
    }
}

#[test]
fn limits_are_read_from_a_list() {
    assert_eq!(limits("posts_hour = 7, reports_day=1").posts_hour, 7);
    assert_eq!(
        limits("posts_hour=7").reports_day,
        Limits::default().reports_day
    );
    for bad in [
        "",
        "posts_hour",
        "posts_hour=0",
        "posts_hour=-1",
        "posts_hour=100001",
        "posts=5",
        "posts_hour=5,posts_hour=6",
    ] {
        assert_eq!(Limits::parse(bad), None, "{bad}");
    }
}

#[test]
fn what_protects_an_account_has_its_own_limit() {
    let [grant, revoke, rotate] =
        ["device.grant", "device.revoke", "account.rotate"].map(|kind| Action::of(kind).unwrap());
    assert!(grant != revoke && grant != rotate && revoke != rotate);
}

#[sqlx::test]
async fn what_the_registry_signs_does_not_spend_the_limit_of_the_account(pool: PgPool) {
    let mut g = Gateway::new(pool).await;
    let (root, registry) = (common::test_key(200), common::test_key(5));
    g.state = limited(&g, "devices_day=1");
    g.state.keys = Arc::new(Keys {
        registry: vec![registry.verifying_key().to_bytes()],
        operator: Vec::new(),
    });
    let rotate = |signer: &SigningKey, new: u8| {
        let effective_at = next_mark(T0 + 4 * DAY);
        let content = [
            (
                "new_account",
                hex::encode(common::test_key(new).verifying_key().to_bytes()).into(),
            ),
            ("effective_at", Json::Int(effective_at)),
        ];
        let event = UnsignedEvent {
            account: g.beto.account,
            signer: signer.verifying_key().to_bytes(),
            created_at: T0,
            kind: "account.rotate".to_owned(),
            tags: Vec::new(),
            content: content.map(|(k, v)| (k.to_owned(), v)).into(),
        };
        String::from_utf8(event.sign(signer).unwrap().to_canonical_vec()).unwrap()
    };
    g.send(&rotate(&root, 210))
        .await
        .expect("the first one fits");
    assert_eq!(g.send(&rotate(&root, 211)).await, too_many());
    for new in 212..215 {
        g.send(&rotate(&registry, new)).await.expect("no limit");
    }
}
