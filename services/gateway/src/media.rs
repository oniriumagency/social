//! Imágenes (`docs/06` §7, F1-T12, ADR-053).
//!
//! `PUT /v1/media/{cid}` recibe una imagen, la comprueba entera antes de guardarla y la deja
//! en una carpeta. `GET /v1/media/{cid}` la sirve solo si una publicación o un perfil la usa. Lo que
//! nadie usa se borra un día después.
//!
//! Descodificar un archivo de un desconocido es lo más arriesgado que hace la pasarela: lo
//! hace otro proceso, sin entorno, con tiempo y memoria limitados ([`decode_stdin`]).

use std::io::{self, Cursor, Read};
use std::path::{Path as FsPath, PathBuf};
use std::process::{ExitCode, Stdio};
use std::sync::Arc;
use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::extract::{Path, State};
use axum::http::header::{
    CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS,
};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use image::{ImageDecoder, ImageFormat, ImageReader, Limits};
use social_core::ErrorCode;
use social_media::{Digest, Format, Info, MAX_BYTES, MAX_SIDE, MediaError, check, is_cid};
use sqlx::PgPool;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tokio::sync::Semaphore;
use tokio::task::JoinHandle;
use utoipa::openapi::schema::{KnownFormat, ObjectBuilder, SchemaFormat, Type};
use utoipa::openapi::{RefOr, Schema};
use utoipa::{PartialSchema, ToSchema};

use crate::auth;
use crate::db::DbError;
use crate::error::{ApiCode, ApiError, ErrorBody};
use crate::ingest;
use crate::limits::Action;
use crate::partitions::now_unix;
use crate::state::AppState;
use crate::store;

/// `purpose` del `auth.request` que autoriza una subida. Su `nonce` es la huella del archivo:
/// el permiso no sirve para subir otro.
pub const PURPOSE: &str = "media_upload";
/// Orden del binario que ejecuta [`decode_stdin`].
pub const DECODE_COMMAND: &str = "decode-image";
/// Nivel mínimo para subir imágenes (`docs/05` §4).
const MIN_LEVEL: u8 = 2;
/// Segundos que se guarda una imagen que nadie ha publicado.
pub const ORPHAN_SECS: i64 = 86_400;
/// Cada cuánto se buscan.
pub const CLEAN_INTERVAL: Duration = Duration::from_secs(3600);
const CLEAN_BATCH: i64 = 100;

/// Imágenes que se descodifican a la vez.
const DECODERS: usize = 2;
/// Subidas que se atienden a la vez. Cada una puede ocupar 5 MB de memoria.
pub const MAX_UPLOADS: usize = 32;
/// Lo que puede tardar en llegar un archivo. Sin plazo, unas pocas lentas ocuparían todo.
const UPLOAD_TIMEOUT: Duration = Duration::from_secs(120);
const DECODE_TIMEOUT: Duration = Duration::from_secs(10);
/// Memoria para los píxeles de una imagen.
const DECODE_MEMORY: u64 = 256 * 1024 * 1024;
/// El proceso terminó bien y la imagen no vale. Un fallo suyo tiene otro código.
const NOT_AN_IMAGE: u8 = 3;

/// Dónde se guardan las imágenes y con qué programa se comprueban.
#[derive(Debug, Clone)]
pub struct Media {
    dir: PathBuf,
    decoder: PathBuf,
    slots: Arc<Semaphore>,
    /// Sitios libres para subidas.
    pub uploads: Arc<Semaphore>,
}

impl Media {
    /// Guarda en `dir`. `decoder` es el binario de la pasarela.
    #[must_use]
    pub fn new(dir: PathBuf, decoder: PathBuf) -> Self {
        Self {
            dir,
            decoder,
            slots: Arc::new(Semaphore::new(DECODERS)),
            uploads: Arc::new(Semaphore::new(MAX_UPLOADS)),
        }
    }

    /// Dónde va un `cid` ya comprobado.
    fn path(&self, cid: &str) -> PathBuf {
        self.dir.join(cid.get(3..5).unwrap_or("_")).join(cid)
    }

    /// Escribe el archivo entero o nada.
    async fn write(&self, cid: &str, bytes: &[u8]) -> io::Result<()> {
        let path = self.path(cid);
        let partial = path.with_extension("tmp");
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let mut file = tokio::fs::File::create(&partial).await?;
        file.write_all(bytes).await?;
        file.sync_all().await?;
        drop(file);
        tokio::fs::rename(&partial, &path).await
    }

    async fn remove(&self, cid: &str) -> io::Result<()> {
        match tokio::fs::remove_file(self.path(cid)).await {
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
            done => done,
        }
    }

    /// Si la imagen se descodifica entera. Lo hace otro proceso.
    async fn decodes(&self, bytes: &[u8]) -> io::Result<bool> {
        let _slot = self.slots.acquire().await.map_err(io::Error::other)?;
        let mut command = Command::new(&self.decoder);
        // Sin entorno: ahí está la contraseña de la base.
        command.arg(DECODE_COMMAND).env_clear();
        // Windows no arranca algunos programas sin ella.
        if let Some(root) = std::env::var_os("SystemRoot") {
            command.env("SystemRoot", root);
        }
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()?;
        let mut stdin = child.stdin.take().ok_or(io::ErrorKind::BrokenPipe)?;
        let work = async {
            // Si dejó de leer, su código de salida dice por qué.
            let _ = stdin.write_all(bytes).await;
            drop(stdin);
            child.wait().await
        };
        let status = tokio::time::timeout(DECODE_TIMEOUT, work).await;
        match status {
            Ok(status) => match status?.code() {
                Some(0) => Ok(true),
                Some(code) if code == i32::from(NOT_AN_IMAGE) => Ok(false),
                _ => {
                    tracing::warn!("the image decoder failed");
                    Ok(false)
                }
            },
            // Una imagen que cabe en los límites no tarda tanto.
            Err(_) => {
                tracing::warn!("the image decoder took too long");
                Ok(false)
            }
        }
    }
}

/// Lo que hace el proceso aparte: lee una imagen de la entrada y la descodifica entera.
pub fn decode_stdin() -> ExitCode {
    let mut bytes = Vec::new();
    let limit = MAX_BYTES as u64 + 1;
    if io::stdin()
        .lock()
        .take(limit)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return ExitCode::FAILURE;
    }
    if check(&bytes).is_ok_and(|info| decode(&bytes, info).is_some()) {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(NOT_AN_IMAGE)
    }
}

fn decode(bytes: &[u8], info: Info) -> Option<()> {
    let format = match info.format {
        Format::Jpeg => ImageFormat::Jpeg,
        Format::Png => ImageFormat::Png,
        Format::WebP => ImageFormat::WebP,
    };
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(DECODE_MEMORY);
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    reader.limits(limits);
    let decoder = reader.into_decoder().ok()?;
    if decoder.dimensions() != (info.width, info.height) {
        return None;
    }
    let mut pixels = vec![0; usize::try_from(decoder.total_bytes()).ok()?];
    decoder.read_image(&mut pixels).ok()
}

/// Un archivo, en la OpenAPI.
pub struct Binary;

impl PartialSchema for Binary {
    fn schema() -> RefOr<Schema> {
        ObjectBuilder::new()
            .schema_type(Type::String)
            .format(Some(SchemaFormat::KnownFormat(KnownFormat::Binary)))
            .into()
    }
}

impl ToSchema for Binary {}

/// Sube una imagen sin metadatos. Repetirla no hace nada.
///
/// `Authorization` lleva `Social ` y un `auth.request` de hace menos de un minuto, firmado por
/// el dispositivo, con `purpose` `media_upload` y la huella BLAKE3 del archivo en `nonce`.
/// Hace falta nivel 2.
#[utoipa::path(
    put,
    path = "/v1/media/{cid}",
    params(
        ("cid" = String, Path, description = "Identificador de contenido (docs/06 §7)"),
        ("authorization" = String, Header, description = "`Social ` y el evento `auth.request`"),
    ),
    request_body(content = Binary, content_type = "application/octet-stream"),
    responses(
        (status = 204, description = "Guardada"),
        (status = 400, description = "No vale", body = ErrorBody),
        (status = 401, description = "El permiso no es para esto", body = ErrorBody),
        (status = 403, description = "La imagen está bloqueada, o la cuenta, suspendida", body = ErrorBody),
        (status = 413, description = "Es demasiado grande", body = ErrorBody),
        (status = 429, description = "Demasiadas subidas; `Retry-After` dice cuánto esperar", body = ErrorBody),
        (status = 500, description = "Fallo interno", body = ErrorBody),
        (status = 503, description = "Ahora no se puede; vale reintentar", body = ErrorBody),
    )
)]
pub async fn put_media(
    State(state): State<AppState>,
    Path(cid): Path<String>,
    headers: HeaderMap,
    body: Body,
) -> Result<StatusCode, ApiError> {
    let Some(media) = &state.media else {
        return Err(ApiError::new(
            ApiCode::MediaUnavailable,
            "esta pasarela no guarda imágenes",
        ));
    };
    // Primero el permiso: sin él no se lee el archivo.
    let (account, allowed) = authorize(&state, &headers).await?;
    let now = (state.clock)();
    state.limiter.check(&account, Action::Upload, None, now)?;
    let busy = |_| ApiError::new(ApiCode::MediaBusy, "hay demasiadas subidas: reintenta");
    let _place = media.uploads.try_acquire().map_err(busy)?;
    let bytes = tokio::time::timeout(UPLOAD_TIMEOUT, to_bytes(body, MAX_BYTES))
        .await
        .map_err(|_| ApiError::new(ApiCode::MediaBusy, "el archivo tardó demasiado"))?
        .map_err(read_error)?;
    let digest = Digest::of(&bytes);
    if allowed != *digest.as_bytes() {
        return Err(auth::invalid("el permiso es para otro archivo"));
    }
    if digest.cid() != cid {
        return Err(ApiError::new(
            ApiCode::MediaMismatch,
            "el cid no es el de este archivo",
        ));
    }
    let blocked = store::media_blocked(&state.pool, std::slice::from_ref(&cid));
    if blocked.await.map_err(|e| lookup_failed(&e))? {
        return Err(ApiError::new(
            ApiCode::MediaBlocked,
            "la imagen está bloqueada por moderación",
        ));
    }
    // Cuenta aunque no valga: abrirla es lo que más cuesta.
    state.limiter.take(&account, Action::Upload, None, now)?;
    let info = check(&bytes)?;
    if !media.decodes(&bytes).await.map_err(|e| failed(&e))? {
        return Err(MediaError::Corrupt.into());
    }
    save(&state.pool, media, &cid, info, &bytes, (state.clock)()).await?;
    // Igual si ya estaba: no se dice qué ha subido otra persona.
    Ok(StatusCode::NO_CONTENT)
}

/// Quién sube y la huella que autoriza el `auth.request` de la cabecera.
async fn authorize(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<([u8; 32], [u8; 32]), ApiError> {
    let (event, level) = auth::permission(state, headers, PURPOSE).await?;
    if level.is_none_or(|level| level < MIN_LEVEL) {
        return Err(ApiError::new(
            ApiCode::Core(ErrorCode::LevelInsufficient),
            "subir imágenes exige nivel 2",
        ));
    }
    let suspended = store::suspended(&state.pool, event.account(), event.created_at());
    if suspended.await.map_err(|e| lookup_failed(&e))? {
        return Err(ingest::suspended());
    }
    let digest = auth::nonce(&event).ok_or_else(|| auth::invalid("falta la huella"))?;
    Ok((*event.account(), digest))
}

/// Anota la imagen y escribe el archivo. La fila queda bloqueada hasta el final: ni otra
/// subida ni el borrado de huérfanas tocan el archivo mientras tanto.
async fn save(
    pool: &PgPool,
    media: &Media,
    cid: &str,
    info: Info,
    bytes: &[u8],
    now: i64,
) -> Result<(), ApiError> {
    let int = |n: usize| i32::try_from(n).map_err(|_| ApiError::internal());
    let mut tx = pool.begin().await.map_err(|e| db_failed(&e))?;
    sqlx::query!(
        "INSERT INTO media (cid, type, width, height, bytes, uploaded_at)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (cid) DO UPDATE SET uploaded_at = EXCLUDED.uploaded_at",
        cid,
        info.format.mime(),
        int(info.width as usize)?,
        int(info.height as usize)?,
        int(bytes.len())?,
        now
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| db_failed(&e))?;
    media.write(cid, bytes).await.map_err(|e| failed(&e))?;
    tx.commit().await.map_err(|e| db_failed(&e))
}

/// Una imagen que usa alguna publicación o algún perfil. Quien la recibe comprueba su `cid`.
#[utoipa::path(
    get,
    path = "/v1/media/{cid}",
    params(("cid" = String, Path, description = "Identificador de contenido (docs/06 §7)")),
    responses(
        (status = 200, description = "La imagen", body = Binary, content_type = "image/*"),
        (status = 404, description = "No está, nadie la ha publicado o está bloqueada", body = ErrorBody),
        (status = 500, description = "Fallo interno", body = ErrorBody),
    )
)]
pub async fn get_media(
    State(state): State<AppState>,
    Path(cid): Path<String>,
) -> Result<Response, ApiError> {
    let missing = || ApiError::new(ApiCode::NotFound, "image not found");
    let media = state.media.as_ref().ok_or_else(missing)?;
    if !is_cid(&cid) {
        return Err(missing());
    }
    let kind = sqlx::query_scalar!(
        "SELECT type FROM media m WHERE cid = $1 AND (
           EXISTS (SELECT 1 FROM post_media p JOIN events e ON e.id = p.post_id
                   WHERE p.cid = m.cid AND e.deleted_at IS NULL
                     AND NOT EXISTS (SELECT 1 FROM moderation h
                                     WHERE h.target = p.post_id AND h.action = 'hide'))
           OR EXISTS (SELECT 1 FROM profiles f WHERE f.avatar = m.cid))
         AND NOT EXISTS (SELECT 1 FROM moderation b WHERE b.cid = m.cid)",
        cid
    )
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| db_failed(&e))?
    .ok_or_else(missing)?;
    let bytes = tokio::fs::read(media.path(&cid))
        .await
        .map_err(|e| failed(&e))?;
    let headers = [
        (CONTENT_TYPE, kind.as_str()),
        // El navegador no la interpreta como otra cosa, ni aunque se abra sola.
        (X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (CONTENT_SECURITY_POLICY, "default-src 'none'; sandbox"),
        // El contenido de un cid no cambia, pero se puede retirar.
        (CACHE_CONTROL, "public, max-age=3600"),
    ];
    Ok((headers, bytes).into_response())
}

/// Tarea que borra cada `every` las imágenes que nadie publicó.
pub fn start(pool: PgPool, media: Media, every: Duration) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(every);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            interval.tick().await;
            match clean_orphans(&pool, &media, now_unix()).await {
                Ok(0) => tracing::debug!("no orphan images"),
                Ok(deleted) => tracing::info!(deleted, "orphan images deleted"),
                Err(err) => {
                    tracing::error!(code = err.code, error = %err.detail, "orphan image cleaning failed");
                }
            }
        }
    })
}

/// Borra las imágenes que llevan un día sin que las use ninguna publicación ni ningún perfil. Devuelve cuántas.
pub async fn clean_orphans(pool: &PgPool, media: &Media, now: i64) -> Result<usize, DbError> {
    let db = |e: sqlx::Error| DbError::from_sqlx("E_DB", &e);
    let mut total = 0;
    loop {
        let mut tx = pool.begin().await.map_err(db)?;
        let old = sqlx::query_scalar!(
            "SELECT cid FROM media m
             WHERE uploaded_at < $1 AND NOT EXISTS (SELECT 1 FROM post_media p WHERE p.cid = m.cid)
               AND NOT EXISTS (SELECT 1 FROM profiles f WHERE f.avatar = m.cid)
             ORDER BY uploaded_at LIMIT $2 FOR UPDATE SKIP LOCKED",
            now - ORPHAN_SECS,
            CLEAN_BATCH
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        // Con las filas ya bloqueadas nadie más las puede publicar, pero alguien pudo hacerlo
        // justo antes: se mira otra vez.
        let gone = sqlx::query_scalar!(
            "DELETE FROM media m
             WHERE cid = ANY($1) AND NOT EXISTS (SELECT 1 FROM post_media p WHERE p.cid = m.cid)
               AND NOT EXISTS (SELECT 1 FROM profiles f WHERE f.avatar = m.cid)
             RETURNING cid",
            &old
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        for cid in &gone {
            media.remove(cid).await.map_err(|err| DbError {
                code: "E_MEDIA_STORAGE",
                detail: err.kind().to_string(),
            })?;
        }
        tx.commit().await.map_err(db)?;
        total += gone.len();
        if gone.is_empty() {
            return Ok(total);
        }
    }
}

/// Comprueba al arrancar que se puede escribir en la carpeta.
pub async fn check_dir(dir: &FsPath) -> io::Result<()> {
    tokio::fs::create_dir_all(dir).await?;
    let probe = dir.join("write-test.tmp");
    tokio::fs::write(&probe, b"").await?;
    tokio::fs::remove_file(&probe).await
}

fn read_error(err: axum::Error) -> ApiError {
    if err.into_inner().is::<http_body_util::LengthLimitError>() {
        MediaError::TooLarge.into()
    } else {
        MediaError::Corrupt.into()
    }
}

fn failed(err: &io::Error) -> ApiError {
    tracing::error!(code = "E_MEDIA_STORAGE", error = %err.kind(), "image storage failed");
    ApiError::internal()
}

fn db_failed(err: &sqlx::Error) -> ApiError {
    lookup_failed(&DbError::from_sqlx("E_DB", err))
}

fn lookup_failed(err: &DbError) -> ApiError {
    tracing::error!(code = err.code, error = %err.detail, "image lookup failed");
    ApiError::internal()
}
