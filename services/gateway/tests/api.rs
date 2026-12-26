//! Rutas y errores de la API (F1-T01).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::response::IntoResponse;
use http_body_util::BodyExt;
use social_core::{CoreError, ErrorCode, MAX_EVENT_BYTES, MAX_TAGS, PROTOCOL_VERSION};
use social_gateway::{ApiCode, ApiError, app};
use tower::ServiceExt;

async fn call(method: &str, uri: &str) -> (StatusCode, serde_json::Value) {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::empty())
        .expect("request");
    let res = app(common::offline_state())
        .oneshot(req)
        .await
        .expect("response");
    let status = res.status();
    let bytes = res.into_body().collect().await.expect("body").to_bytes();
    (status, serde_json::from_slice(&bytes).expect("json"))
}

#[tokio::test]
async fn info_reports_protocol_and_limits() {
    let (status, body) = call("GET", "/v1/info").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["protocol_versions"],
        serde_json::json!([PROTOCOL_VERSION])
    );
    assert_eq!(body["registry_keys"], serde_json::json!([]));
    assert_eq!(body["limits"]["max_event_bytes"], MAX_EVENT_BYTES);
    assert_eq!(body["limits"]["max_tags"], MAX_TAGS);
    assert_eq!(body["gateway_version"], env!("CARGO_PKG_VERSION"));
    assert!(body.get("catalog_version").is_none());
}

#[tokio::test]
async fn unknown_route_is_e_not_found() {
    let (status, body) = call("GET", "/v1/nope").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], "E_NOT_FOUND");
}

#[tokio::test]
async fn wrong_method_is_e_method_not_allowed() {
    let (status, body) = call("POST", "/v1/info").await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(body["error"]["code"], "E_METHOD_NOT_ALLOWED");
}

/// La descripción publicada es la de las rutas de verdad.
#[test]
fn the_published_openapi_matches_the_routes() {
    let path = format!(
        "{}/../../spec/openapi/gateway.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let published = std::fs::read_to_string(path).expect("spec/openapi/gateway.json");
    let current = social_gateway::openapi::document().expect("openapi");
    assert_eq!(
        published.replace("\r\n", "\n"),
        current,
        "ejecuta `pnpm spec:gen`"
    );
}

/// Lo que contesta la pasarela lleva justo los campos que dice la descripción.
#[tokio::test]
async fn answers_have_the_described_fields() {
    let doc: serde_json::Value =
        serde_json::from_str(&social_gateway::openapi::document().expect("openapi")).expect("json");
    let schemas = &doc["components"]["schemas"];
    let keys = |v: &serde_json::Value| -> Vec<String> {
        v.as_object().expect("object").keys().cloned().collect()
    };
    let required = |name: &str| -> Vec<String> {
        let mut list: Vec<String> =
            serde_json::from_value(schemas[name]["required"].clone()).expect("required");
        list.sort();
        list
    };
    let (_, info) = call("GET", "/v1/info").await;
    assert_eq!(keys(&info), required("Info"));
    assert_eq!(keys(&info["limits"]), required("Limits"));
    let (_, error) = call("GET", "/v1/nope").await;
    assert_eq!(keys(&error), required("ErrorBody"));
    assert_eq!(keys(&error["error"]), required("ErrorDetail"));
    let codes = schemas["ErrorCode"]["enum"].as_array().expect("codes");
    assert!(codes.contains(&error["error"]["code"]));
    assert!(codes.contains(&"E_SIG_INVALID".into()));
}

#[tokio::test]
async fn core_errors_keep_their_code_on_the_wire() {
    for &code in ErrorCode::ALL {
        let err = ApiError::from(CoreError {
            code,
            detail: "content.text".into(),
        });
        let res = err.into_response();
        let expected = if code == ErrorCode::EventTooLarge {
            StatusCode::PAYLOAD_TOO_LARGE
        } else {
            StatusCode::BAD_REQUEST
        };
        assert_eq!(res.status(), expected, "{code}");
        let bytes = res.into_body().collect().await.expect("body").to_bytes();
        let body: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
        assert_eq!(body["error"]["code"], code.as_str());
        assert_eq!(body["error"]["message"], "content.text");
    }
}

#[test]
fn gateway_codes_do_not_collide_with_core_codes() {
    for gw in ApiCode::GATEWAY {
        assert!(ErrorCode::parse(gw.as_str()).is_none(), "{gw}");
        assert!(gw.as_str().starts_with("E_"));
    }
}

#[tokio::test]
async fn internal_errors_hide_the_detail() {
    let res = ApiError::internal().into_response();
    assert_eq!(res.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let bytes = res.into_body().collect().await.expect("body").to_bytes();
    let body: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(
        body,
        serde_json::json!({"error": {"code": "E_INTERNAL", "message": "internal error"}})
    );
}
