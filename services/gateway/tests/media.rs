//! Imágenes: subida, comprobación, lectura y borrado de huérfanas (F1-T12, ADR-053).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::collections::BTreeMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use axum::body::{Body, Bytes};
use axum::http::{HeaderMap, Request, StatusCode};
use http_body_util::BodyExt;
use image::{DynamicImage, ImageFormat, RgbImage};
use serde_json::Value;
use social_core::vectors::{T0, ZONE, load_context};
use social_core::{Json, UnsignedEvent};
use social_crypto::SigningKey;
use social_gateway::limits::{Limiter, Limits};
use social_gateway::media::{self, Media, ORPHAN_SECS, PURPOSE};
use social_gateway::{AppState, Keys, app};
use social_media::{Digest, MAX_BYTES, clean};
use sqlx::PgPool;
use tower::ServiceExt;

use common::{THEIRS, key_for, list_service, load_zones, post, suite};

const DAY: i64 = 86_400;

/// Una pasarela con imágenes, y quien publica en ella.
struct Gateway {
    state: AppState,
    media: Media,
    dir: PathBuf,
    clock: Arc<AtomicI64>,
    account: [u8; 32],
    device: SigningKey,
}

impl Gateway {
    /// `test` da nombre a la carpeta: cada prueba tiene la suya.
    async fn new(pool: &PgPool, test: &str, level: u8) -> Self {
        load_zones(pool).await;
        let ctx = load_context(&suite("validation.json")).unwrap();
        let (&(account, device), _) = ctx.grants.iter().next().unwrap();
        sqlx::query(
            "INSERT INTO device_grants (account, device, caps, granted_at, expires_at)
             VALUES ($1, $2, '{post.create,post.delete,auth.request}', $3, $4)",
        )
        .bind(&account[..])
        .bind(&device[..])
        .bind(T0 - DAY)
        .bind(T0 + 9 * DAY)
        .execute(pool)
        .await
        .unwrap();
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("media-{test}"));
        let _ = std::fs::remove_dir_all(&dir);
        media::check_dir(&dir).await.unwrap();
        let media = Media::new(dir.clone(), env!("CARGO_BIN_EXE_social-gateway").into());
        let clock = Arc::new(AtomicI64::new(T0));
        let now = Arc::clone(&clock);
        let levels = list_service(THEIRS, move |_, _| level).await;
        let state = AppState::new(pool.clone(), Keys::default())
            .with_levels(Some(levels))
            .with_media(Some(media.clone()))
            .with_clock(move || now.load(Ordering::Relaxed));
        Self {
            state,
            media,
            dir,
            clock,
            account,
            device: key_for(device),
        }
    }

    fn sign(&self, kind: &str, at: i64, content: BTreeMap<String, Json>) -> Vec<u8> {
        UnsignedEvent {
            account: self.account,
            signer: self.device.verifying_key().to_bytes(),
            created_at: at,
            kind: kind.to_owned(),
            tags: Vec::new(),
            content,
        }
        .sign(&self.device)
        .unwrap()
        .to_canonical_vec()
    }

    /// La cabecera que autoriza a subir `bytes`.
    fn permission(&self, purpose: &str, at: i64, bytes: &[u8]) -> Vec<u8> {
        let nonce = hex::encode(Digest::of(bytes).as_bytes());
        let content = [("purpose", purpose.into()), ("nonce", nonce.into())];
        let event = self.sign(
            "auth.request",
            at,
            content.map(|(k, v): (&str, Json)| (k.to_owned(), v)).into(),
        );
        [b"Social ", &event[..]].concat()
    }

    async fn call(&self, req: Request<Body>) -> (StatusCode, HeaderMap, Bytes) {
        let res = app(self.state.clone()).oneshot(req).await.unwrap();
        let (status, headers) = (res.status(), res.headers().clone());
        let body = res.into_body().collect().await.unwrap().to_bytes();
        (status, headers, body)
    }

    async fn put(&self, cid: &str, permission: Option<Vec<u8>>, body: Vec<u8>) -> (u16, String) {
        let mut req = Request::put(format!("/v1/media/{cid}"));
        if let Some(permission) = permission {
            req = req.header("authorization", permission);
        }
        let (status, _, body) = self.call(req.body(body.into()).unwrap()).await;
        let code = serde_json::from_slice::<Value>(&body)
            .map(|body| body["error"]["code"].as_str().unwrap().to_owned())
            .unwrap_or_default();
        (status.as_u16(), code)
    }

    /// Sube `bytes` como lo haría la app.
    async fn upload(&self, bytes: &[u8]) -> (u16, String) {
        let permission = self.permission(PURPOSE, self.now(), bytes);
        let cid = Digest::of(bytes).cid();
        self.put(&cid, Some(permission), bytes.to_vec()).await
    }

    async fn get(&self, cid: &str) -> (StatusCode, HeaderMap, Bytes) {
        let req = Request::get(format!("/v1/media/{cid}"));
        self.call(req.body(Body::empty()).unwrap()).await
    }

    /// Una publicación con esas imágenes.
    fn post_with(&self, cids: &[&str]) -> Vec<u8> {
        let zone = [("id", ZONE), ("mode", "home")].map(|(k, v)| (k.to_owned(), Json::from(v)));
        let cids = cids.iter().map(|&cid| cid.into()).collect();
        let content = BTreeMap::from([
            ("text".to_owned(), "hola".into()),
            ("lang".to_owned(), "es".into()),
            ("zone".to_owned(), Json::Object(zone.into())),
            ("media".to_owned(), Json::Array(cids)),
        ]);
        self.sign("post.create", self.now(), content)
    }

    fn now(&self) -> i64 {
        self.clock.load(Ordering::Relaxed)
    }

    /// Los archivos guardados.
    fn files(&self) -> Vec<String> {
        let mut out = Vec::new();
        for folder in std::fs::read_dir(&self.dir).unwrap() {
            for file in std::fs::read_dir(folder.unwrap().path()).unwrap() {
                out.push(file.unwrap().file_name().into_string().unwrap());
            }
        }
        out.sort();
        out
    }
}

fn encoded(seed: u8, side: u32, format: ImageFormat) -> Vec<u8> {
    let pixels = RgbImage::from_fn(side, side, |x, y| {
        image::Rgb([seed, (x * 3) as u8, (y * 5) as u8])
    });
    let mut out = Cursor::new(Vec::new());
    DynamicImage::from(pixels)
        .write_to(&mut out, format)
        .unwrap();
    out.into_inner()
}

/// Una imagen inventada y limpia.
fn picture(seed: u8, format: ImageFormat) -> Vec<u8> {
    clean(&encoded(seed, 32, format)).unwrap().bytes
}

fn refused(status: u16, code: &str) -> (u16, String) {
    (status, code.to_owned())
}

const DONE: (u16, String) = (204, String::new());

#[sqlx::test]
async fn an_image_is_served_only_once_a_post_uses_it(pool: PgPool) {
    let gateway = Gateway::new(&pool, "served", 2).await;
    for (seed, format, mime) in [
        (1, ImageFormat::Jpeg, "image/jpeg"),
        (2, ImageFormat::Png, "image/png"),
        (3, ImageFormat::WebP, "image/webp"),
    ] {
        let bytes = picture(seed, format);
        let cid = Digest::of(&bytes).cid();
        // Publicarla antes de subirla no vale, y no deja nada a medias.
        let event = gateway.post_with(&[&cid]);
        let (status, body) = post(&gateway.state, event.clone()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(body["error"]["code"], "E_MEDIA_MISSING");

        assert_eq!(gateway.upload(&bytes).await, DONE);
        assert_eq!(gateway.upload(&bytes).await, DONE);
        assert_eq!(gateway.get(&cid).await.0, StatusCode::NOT_FOUND);

        assert_eq!(post(&gateway.state, event).await.0, StatusCode::CREATED);
        let (status, headers, served) = gateway.get(&cid).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers["content-type"], mime);
        assert_eq!(headers["x-content-type-options"], "nosniff");
        assert_eq!(
            headers["content-security-policy"],
            "default-src 'none'; sandbox"
        );
        assert!(served == bytes);
    }
    for odd in ["b3_", "..%2f..%2fetc%2fpasswd", "%00"] {
        assert_eq!(gateway.get(odd).await.0, StatusCode::NOT_FOUND);
    }
}

/// Borrar una publicación se lleva sus imágenes, salvo las que use otra.
#[sqlx::test]
async fn deleting_a_post_takes_the_images_nobody_else_uses(pool: PgPool) {
    let gateway = Gateway::new(&pool, "deleted", 2).await;
    let [own, shared] = [1, 2].map(|seed| picture(seed, ImageFormat::Png));
    for bytes in [&own, &shared] {
        assert_eq!(gateway.upload(bytes).await, DONE);
    }
    let [own, shared] = [&own, &shared].map(|bytes| Digest::of(bytes).cid());
    let (_, first) = post(&gateway.state, gateway.post_with(&[&own, &shared])).await;
    let (status, _) = post(&gateway.state, gateway.post_with(&[&shared])).await;
    assert_eq!(status, StatusCode::CREATED);

    let target = Json::from(first["id"].as_str().unwrap());
    let content = BTreeMap::from([("target".to_owned(), target)]);
    let delete = gateway.sign("post.delete", T0, content);
    assert_eq!(post(&gateway.state, delete).await.0, StatusCode::CREATED);

    // Deja de servirse en el acto, y el archivo desaparece cuando cumple un día.
    assert_eq!(gateway.get(&own).await.0, StatusCode::NOT_FOUND);
    assert_eq!(gateway.get(&shared).await.0, StatusCode::OK);
    let later = T0 + ORPHAN_SECS + 1;
    let gone = media::clean_orphans(&pool, &gateway.media, later).await;
    assert_eq!(gone.unwrap(), 1);
    assert_eq!(gateway.files(), [shared]);
}

#[sqlx::test]
async fn an_image_with_its_place_is_refused_and_never_stored(pool: PgPool) {
    let gateway = Gateway::new(&pool, "place", 2).await;
    let clean_one = picture(1, ImageFormat::Jpeg);
    // Un EXIF con un GPS inventado: latitud 1° 2' 3" norte.
    let mut exif =
        b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x88\x25\0\x04\0\0\0\x01\0\0\0\x1a\0\0\0\0".to_vec();
    exif.extend(b"\0\x02\0\x01\0\x02\0\0\0\x02N\0\0\0\0\x02\0\x05\0\0\0\x03\0\0\0\x38\0\0\0\0");
    exif.extend(b"\0\0\0\x01\0\0\0\x01\0\0\0\x02\0\0\0\x01\0\0\0\x03\0\0\0\x01");
    let len = u16::try_from(exif.len() + 2).unwrap().to_be_bytes();
    let located = [&clean_one[..2], &[0xff, 0xe1], &len, &exif, &clean_one[2..]].concat();
    let read = |bytes: &[u8]| {
        let mut reader = image::ImageReader::new(Cursor::new(bytes.to_vec()));
        reader.set_format(ImageFormat::Jpeg);
        let mut decoder = reader.into_decoder().unwrap();
        image::ImageDecoder::exif_metadata(&mut decoder).unwrap()
    };
    assert!(read(&located).is_some() && read(&clean_one).is_none());

    assert_eq!(
        gateway.upload(&located).await,
        refused(400, "E_MEDIA_METADATA")
    );
    let tail = [&clean_one[..], b"hidden"].concat();
    assert_eq!(
        gateway.upload(&tail).await,
        refused(400, "E_MEDIA_METADATA")
    );
    assert!(gateway.files().is_empty());
}

#[sqlx::test]
async fn only_real_images_within_the_limits_are_stored(pool: PgPool) {
    let gateway = Gateway::new(&pool, "limits", 2).await;
    let good = picture(1, ImageFormat::Png);
    // Bien por fuera, pero sus píxeles no se descodifican: solo lo ve el otro proceso.
    let mut broken = good.clone();
    let data = broken.windows(4).position(|w| w == b"IDAT").unwrap() + 4;
    broken[data..data + 8].fill(0xee);
    assert!(social_media::check(&broken).is_ok());
    let wide = clean(&encoded(1, 4097, ImageFormat::Png)).unwrap().bytes;
    for (bytes, status, code) in [
        (broken, 400, "E_MEDIA_CORRUPT"),
        (b"<svg onload=alert(1)>".to_vec(), 400, "E_MEDIA_FORMAT"),
        (Vec::new(), 400, "E_MEDIA_FORMAT"),
        (wide, 400, "E_MEDIA_DIMENSIONS"),
        (vec![0xff; MAX_BYTES + 1], 413, "E_MEDIA_TOO_LARGE"),
    ] {
        assert_eq!(gateway.upload(&bytes).await, refused(status, code));
    }
    assert!(gateway.files().is_empty());
}

#[sqlx::test]
async fn a_permission_is_only_for_its_file_and_its_minute(pool: PgPool) {
    let gateway = Gateway::new(&pool, "permission", 2).await;
    let bytes = picture(1, ImageFormat::Png);
    let other = picture(2, ImageFormat::Png);
    let cid = Digest::of(&bytes).cid();
    let good = gateway.permission(PURPOSE, T0, &bytes);
    let invalid = refused(401, "E_AUTH_INVALID");

    let raw = good.strip_prefix(b"Social ").unwrap().to_vec();
    let another_kind = [b"Social ", &gateway.post_with(&[])[..]].concat();
    for permission in [
        None,
        Some(raw),
        Some(another_kind),
        Some(gateway.permission("status", T0, &bytes)),
        Some(gateway.permission(PURPOSE, T0, &other)),
    ] {
        assert_eq!(gateway.put(&cid, permission, bytes.clone()).await, invalid);
    }
    for at in [T0 - 61, T0 + 61] {
        let old = gateway.permission(PURPOSE, at, &bytes);
        let answer = gateway.put(&cid, Some(old), bytes.clone()).await;
        assert_eq!(answer, refused(400, "E_CLOCK_SKEW"));
    }
    let mut forged = good.clone();
    let at = forged.windows(7).position(|w| w == b"\"sig\":\"").unwrap() + 7;
    forged[at] = if forged[at] == b'0' { b'1' } else { b'0' };
    let answer = gateway.put(&cid, Some(forged), bytes.clone()).await;
    assert_eq!(answer, refused(400, "E_SIG_INVALID"));
    let wrong = Digest::of(&other).cid();
    let answer = gateway.put(&wrong, Some(good.clone()), bytes.clone()).await;
    assert_eq!(answer, refused(400, "E_MEDIA_MISMATCH"));
    assert!(gateway.files().is_empty());

    assert_eq!(gateway.put(&cid, Some(good), bytes).await, DONE);
    assert_eq!(gateway.files(), [cid]);
}

#[sqlx::test]
async fn level_one_cannot_upload(pool: PgPool) {
    let gateway = Gateway::new(&pool, "level", 1).await;
    let bytes = picture(1, ImageFormat::Png);
    let answer = gateway.upload(&bytes).await;
    assert_eq!(answer, refused(400, "E_LEVEL_INSUFFICIENT"));
}

#[sqlx::test]
async fn without_a_folder_there_are_no_images(pool: PgPool) {
    let mut gateway = Gateway::new(&pool, "none", 2).await;
    gateway.state.media = None;
    let bytes = picture(1, ImageFormat::Png);
    let answer = gateway.upload(&bytes).await;
    assert_eq!(answer, refused(503, "E_MEDIA_UNAVAILABLE"));
}

#[sqlx::test]
async fn uploads_beyond_the_limit_are_told_to_retry(pool: PgPool) {
    let gateway = Gateway::new(&pool, "busy", 2).await;
    let bytes = picture(1, ImageFormat::Png);
    let all = u32::try_from(media::MAX_UPLOADS).unwrap();
    let taken = gateway.media.uploads.try_acquire_many(all).unwrap();
    // Sin permiso no se llega a saber si hay sitio.
    let cid = Digest::of(&bytes).cid();
    let answer = gateway.put(&cid, None, bytes.clone()).await;
    assert_eq!(answer, refused(401, "E_AUTH_INVALID"));
    assert_eq!(gateway.upload(&bytes).await, refused(503, "E_MEDIA_BUSY"));
    drop(taken);
    assert_eq!(gateway.upload(&bytes).await, DONE);
}

#[sqlx::test]
async fn an_account_uploads_only_so_many_a_day(pool: PgPool) {
    let mut gateway = Gateway::new(&pool, "daily", 2).await;
    let limits = Limits::parse("uploads_day=2").unwrap();
    gateway.state = gateway
        .state
        .clone()
        .with_limiter(Limiter::new(limits, Vec::new()));
    let bytes = picture(1, ImageFormat::Png);
    // Lo que no vale también cuenta: abrirlo es lo que cuesta.
    let broken = gateway.upload(b"no es una imagen").await;
    assert_eq!(broken, refused(400, "E_MEDIA_FORMAT"));
    assert_eq!(gateway.upload(&bytes).await, DONE);
    let again = gateway.upload(&picture(2, ImageFormat::Png)).await;
    assert_eq!(again, refused(429, "E_RATE_LIMITED"));
    gateway.clock.store(T0 + DAY, Ordering::Relaxed);
    assert_eq!(gateway.upload(&bytes).await, DONE);
}

#[sqlx::test]
async fn unused_images_are_deleted_after_a_day(pool: PgPool) {
    let gateway = Gateway::new(&pool, "orphans", 2).await;
    let [used, orphan, again] = [1, 2, 3].map(|seed| picture(seed, ImageFormat::Png));
    let cid = |bytes: &[u8]| Digest::of(bytes).cid();
    for bytes in [&used, &orphan, &again] {
        assert_eq!(gateway.upload(bytes).await, DONE);
    }
    // La misma dos veces en una publicación, y otra vez en otra.
    let twice = gateway.post_with(&[&cid(&used), &cid(&used)]);
    assert_eq!(post(&gateway.state, twice).await.0, StatusCode::CREATED);
    let once = gateway.post_with(&[&cid(&used)]);
    assert_eq!(post(&gateway.state, once).await.0, StatusCode::CREATED);

    // Volver a subirla cuenta de nuevo el día.
    gateway.clock.store(T0 + 600, Ordering::Relaxed);
    assert_eq!(gateway.upload(&again).await, DONE);

    let clean = |now| media::clean_orphans(&pool, &gateway.media, now);
    assert_eq!(clean(T0 + ORPHAN_SECS).await.unwrap(), 0);
    assert_eq!(clean(T0 + ORPHAN_SECS + 1).await.unwrap(), 1);
    let mut left = [cid(&used), cid(&again)];
    left.sort();
    assert_eq!(gateway.files(), left);
    assert_eq!(clean(T0 + 9 * DAY).await.unwrap(), 1);
    assert_eq!(gateway.files(), [cid(&used)]);
    assert_eq!(gateway.get(&cid(&used)).await.0, StatusCode::OK);
}

/// Borrar huérfanas y publicar a la vez: o se publica con su imagen, o no se publica.
#[sqlx::test]
async fn cleaning_never_takes_an_image_being_published(pool: PgPool) {
    let gateway = Gateway::new(&pool, "race", 2).await;
    let deleted = Mutex::new(0);
    for seed in 0..12 {
        let bytes = picture(seed, ImageFormat::Png);
        assert_eq!(gateway.upload(&bytes).await, DONE);
        let cid = Digest::of(&bytes).cid();
        let (published, cleaned) = tokio::join!(
            post(&gateway.state, gateway.post_with(&[&cid])),
            media::clean_orphans(&pool, &gateway.media, T0 + 2 * DAY),
        );
        let cleaned = cleaned.unwrap();
        *deleted.lock().unwrap() += cleaned;
        let kept = published.0 == StatusCode::CREATED;
        assert_eq!(kept, cleaned == 0, "{}", published.1);
        assert_eq!(gateway.get(&cid).await.0 == StatusCode::OK, kept);
    }
    assert_eq!(gateway.files().len(), 12 - deleted.into_inner().unwrap());
}
