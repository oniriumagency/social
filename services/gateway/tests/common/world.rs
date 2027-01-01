//! Una pasarela con dos cuentas de prueba, Ana y Beto, y cómo firman sus eventos.

use std::collections::BTreeMap;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::Value;
use social_core::vectors::{T0, ZONE, load_context};
use social_core::{Json, UnsignedEvent};
use social_crypto::SigningKey;
use social_gateway::{AppState, Keys, app};
use sqlx::PgPool;
use tower::ServiceExt;

use super::{THEIRS, key_for, list_service, load_zones, post, suite, test_key};

pub const DAY: i64 = 86_400;

/// Quien publica: una cuenta con su dispositivo.
pub struct Author {
    pub account: [u8; 32],
    pub device: SigningKey,
}

pub struct Gateway {
    pub pool: PgPool,
    pub state: AppState,
    pub ana: Author,
    pub beto: Author,
}

impl Gateway {
    pub async fn new(pool: PgPool) -> Self {
        load_zones(&pool).await;
        let ctx = load_context(&suite("validation.json")).unwrap();
        let (&(account, device), _) = ctx.grants.iter().next().unwrap();
        let ana = Author {
            account,
            device: key_for(device),
        };
        let beto = Author {
            account: test_key(200).verifying_key().to_bytes(),
            device: test_key(201),
        };
        for author in [&ana, &beto] {
            sqlx::query(
                "INSERT INTO device_grants (account, device, caps, granted_at, expires_at)
                 VALUES ($1, $2, '{post.create,post.delete,post.repost,account.profile,reaction.set,follow.set,report.create,auth.request}', $3, $4)",
            )
            .bind(&author.account[..])
            .bind(&author.device.verifying_key().to_bytes()[..])
            .bind(T0 - DAY)
            .bind(T0 + DAY)
            .execute(&pool)
            .await
            .unwrap();
        }
        let state = AppState::new(pool.clone(), Keys::default())
            .with_levels(Some(list_service(THEIRS, |_, _| 2).await))
            .with_clock(|| T0);
        Self {
            pool,
            state,
            ana,
            beto,
        }
    }

    /// Envía un evento y devuelve su id, o el código del rechazo.
    pub async fn send(&self, raw: &str) -> Result<String, (StatusCode, String)> {
        let (status, body) = post(&self.state, raw.to_owned()).await;
        if status.is_success() {
            Ok(body["id"].as_str().unwrap().to_owned())
        } else {
            Err((status, body["error"]["code"].as_str().unwrap().to_owned()))
        }
    }

    /// Publica o responde, y devuelve el evento y su id.
    pub async fn say(&self, who: &Author, at: i64, text: &str, to: Option<(&str, &str)>) -> Post {
        let raw = say(who, at, text, to);
        let id = self.send(&raw).await.expect(text);
        Post { id, raw }
    }

    pub async fn delete(&self, who: &Author, target: &str) -> Post {
        let raw = about(who, "post.delete", T0, target);
        let id = self.send(&raw).await.expect("delete");
        Post { id, raw }
    }

    pub async fn get(&self, uri: &str) -> (StatusCode, Value) {
        let req = Request::builder().uri(uri).body(Body::empty()).unwrap();
        self.call(req).await
    }

    /// Lee algo que solo ve `who`, con su permiso.
    pub async fn get_as(&self, who: &Author, uri: &str) -> (StatusCode, Value) {
        let purpose = match uri.split('?').next() {
            Some("/v1/following") => "read_following",
            Some("/v1/feed/following") => "read_following_feed",
            _ => "read_mine",
        };
        self.get_with(&permission(who, purpose, T0), uri).await
    }

    pub async fn get_with(&self, permission: &str, uri: &str) -> (StatusCode, Value) {
        let req = Request::builder()
            .uri(uri)
            .header("authorization", format!("Social {permission}"))
            .body(Body::empty())
            .unwrap();
        self.call(req).await
    }

    /// Solo el estado, para lo que no es JSON.
    pub async fn status(&self, uri: &str) -> StatusCode {
        let req = Request::builder().uri(uri).body(Body::empty()).unwrap();
        app(self.state.clone()).oneshot(req).await.unwrap().status()
    }

    async fn call(&self, req: Request<Body>) -> (StatusCode, Value) {
        let res = app(self.state.clone()).oneshot(req).await.unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&bytes).expect("json body"))
    }

    pub async fn thread(&self, id: &str) -> Value {
        let (status, page) = self.get(&format!("/v1/events/{id}/thread")).await;
        assert_eq!(status, StatusCode::OK, "{page}");
        page
    }

    pub async fn count(&self, sql: &'static str) -> i64 {
        sqlx::query_scalar(sql).fetch_one(&self.pool).await.unwrap()
    }
}

pub struct Post {
    pub id: String,
    pub raw: String,
}

pub fn sign(who: &Author, kind: &str, at: i64, content: BTreeMap<String, Json>) -> String {
    let event = UnsignedEvent {
        account: who.account,
        signer: who.device.verifying_key().to_bytes(),
        created_at: at,
        kind: kind.to_owned(),
        tags: Vec::new(),
        content,
    };
    String::from_utf8(event.sign(&who.device).unwrap().to_canonical_vec()).unwrap()
}

/// `to` es a quién responde y la raíz.
pub fn say(who: &Author, at: i64, text: &str, to: Option<(&str, &str)>) -> String {
    let zone = [("id", ZONE), ("mode", "home")].map(|(k, v)| (k.to_owned(), Json::from(v)));
    let mut content = BTreeMap::from([
        ("text".to_owned(), Json::from(text)),
        ("lang".to_owned(), Json::from("es")),
        ("zone".to_owned(), Json::Object(zone.into())),
    ]);
    if let Some((parent, root)) = to {
        content.insert("reply_to".to_owned(), Json::from(parent));
        content.insert("root".to_owned(), Json::from(root));
    }
    sign(who, "post.create", at, content)
}

pub fn about(who: &Author, kind: &str, at: i64, target: &str) -> String {
    let content = BTreeMap::from([("target".to_owned(), Json::from(target))]);
    sign(who, kind, at, content)
}

/// Un `auth.request` firmado.
pub fn permission(who: &Author, purpose: &str, at: i64) -> String {
    permission_for(who, purpose, &"0".repeat(64), at)
}

/// Un `auth.request` firmado que dice para qué es exactamente.
pub fn permission_for(who: &Author, purpose: &str, nonce: &str, at: i64) -> String {
    let content =
        [("purpose", purpose), ("nonce", nonce)].map(|(k, v)| (k.to_owned(), Json::from(v)));
    sign(who, "auth.request", at, content.into())
}

pub fn refused(status: StatusCode, code: &str) -> Result<String, (StatusCode, String)> {
    Err((status, code.to_owned()))
}
