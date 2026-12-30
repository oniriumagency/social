//! Almacén de la ingesta en PostgreSQL (F1-T03): el estado que la validación consulta
//! (delegaciones) y la inserción idempotente de eventos, con la proyección de las
//! publicaciones a los feeds de sus zonas (F1-T08).
//!
//! La validación del núcleo es síncrona y consulta un [`ValidationContext`]. Antes de
//! validar, la pasarela carga de la base solo lo que ese evento puede consultar (la
//! delegación de su firmante en su instante) en un [`MemoryContext`], y valida contra él.
//! El nivel de la cuenta no está en la base: lo da la lista pública ([`crate::levels`]).

use social_core::vectors::MemoryContext;
use social_core::{DeviceGrant, Event, Json};
use sqlx::{PgConnection, PgPool};

use crate::db::DbError;
use crate::state::Keys;

/// Lo que la validación necesita saber del evento para cargar su estado. Se toma del JSON
/// sin validar: si falta o no tiene forma, el contexto queda vacío y la validación falla
/// antes del paso 5, que es el primero que lo consulta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lookup {
    /// Cuenta del evento.
    pub account: [u8; 32],
    /// Firmante del evento.
    pub signer: [u8; 32],
    /// Instante del evento.
    pub created_at: i64,
}

impl Lookup {
    /// Extrae cuenta, firmante e instante de los bytes recibidos, si tienen forma.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let value = Json::parse(bytes).ok()?;
        let object = value.as_object()?;
        let key = |name: &str| -> Option<[u8; 32]> {
            let text = object.get(name)?.as_str()?;
            let mut out = [0u8; 32];
            hex::decode_to_slice(text, &mut out).ok()?;
            Some(out)
        };
        Some(Self {
            account: key("account")?,
            signer: key("signer")?,
            created_at: object.get("created_at")?.as_int()?,
        })
    }
}

/// Carga el contexto de validación de un evento.
pub async fn context(
    pool: &PgPool,
    keys: &Keys,
    lookup: Option<Lookup>,
) -> Result<MemoryContext, DbError> {
    let mut ctx = MemoryContext {
        registry_keys: keys.registry.clone(),
        operator_keys: keys.operator.clone(),
        ..MemoryContext::default()
    };
    let Some(l) = lookup else {
        return Ok(ctx);
    };

    // La delegación más reciente con granted_at <= created_at y, por si no la hay, la
    // primera: es lo que `ValidationContext::device_grant` elige entre ellas.
    let grants = sqlx::query!(
        r#"(SELECT caps, granted_at, expires_at, revoked_at FROM device_grants
            WHERE account = $1 AND device = $2 AND granted_at <= $3
            ORDER BY granted_at DESC LIMIT 1)
           UNION ALL
           (SELECT caps, granted_at, expires_at, revoked_at FROM device_grants
            WHERE account = $1 AND device = $2
            ORDER BY granted_at ASC LIMIT 1)"#,
        &l.account[..],
        &l.signer[..],
        l.created_at
    )
    .fetch_all(pool)
    .await
    .map_err(|e| DbError::from_sqlx("E_DB", &e))?;
    let history: Vec<DeviceGrant> = grants
        .into_iter()
        .filter_map(|g| {
            Some(DeviceGrant {
                caps: g.caps?,
                granted_at: g.granted_at?,
                expires_at: g.expires_at?,
                revoked_at: g.revoked_at,
            })
        })
        .collect();
    if !history.is_empty() {
        ctx.grants.insert((l.account, l.signer), history);
    }
    Ok(ctx)
}

/// Bytes exactos de un evento, si está y no se ha borrado.
pub async fn event(pool: &PgPool, id: &[u8; 32]) -> Result<Option<Vec<u8>>, DbError> {
    sqlx::query_scalar!(
        "SELECT raw FROM events WHERE id = $1 AND deleted_at IS NULL",
        &id[..]
    )
    .fetch_optional(pool)
    .await
    .map_err(|e| DbError::from_sqlx("E_DB", &e))
}

/// Qué pasó al guardar un evento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stored {
    /// Es nuevo.
    New,
    /// Ya estaba: la ingesta es idempotente por `id`.
    Known,
    /// No se guardó: es una publicación en una zona que no está en el catálogo.
    ZoneUnknown,
}

/// Guarda un evento validado con sus bytes exactos y, si es una publicación, la pone en los
/// feeds de su zona. O se guarda todo o nada. `level` es el nivel de la cuenta en ese instante.
pub async fn insert_event(
    pool: &PgPool,
    event: &Event,
    raw: &[u8],
    level: Option<u8>,
) -> Result<Stored, DbError> {
    let db = |e: sqlx::Error| DbError::from_sqlx("E_DB", &e);
    let mut tx = pool.begin().await.map_err(db)?;
    let inserted = sqlx::query_scalar!(
        r#"INSERT INTO events (id, account, signer, kind, created_at, raw)
           VALUES ($1, $2, $3, $4, $5, $6)
           ON CONFLICT (id) DO NOTHING
           RETURNING id"#,
        &event.id()[..],
        &event.account()[..],
        &event.signer()[..],
        event.kind(),
        event.created_at(),
        raw
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?;
    if inserted.is_none() {
        return Ok(Stored::Known);
    }
    if event.kind() == "post.create" && !insert_post(&mut tx, event, level).await? {
        return Ok(Stored::ZoneUnknown);
    }
    tx.commit().await.map_err(db)?;
    Ok(Stored::New)
}

/// Proyecta una publicación (`docs/06` §9). Falso si su zona no está en el catálogo.
async fn insert_post(
    tx: &mut PgConnection,
    event: &Event,
    level: Option<u8>,
) -> Result<bool, DbError> {
    let db = |e: sqlx::Error| DbError::from_sqlx("E_DB", &e);
    // La validación ya exigió estos campos y el nivel.
    let (post, level) = Post::of(event).zip(level).ok_or_else(|| DbError {
        code: "E_INTERNAL",
        detail: "a una publicación válida le faltan datos".to_owned(),
    })?;
    let known = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM zones WHERE id = $1) AS "known!""#,
        post.zone
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    if !known {
        return Ok(false);
    }
    sqlx::query!(
        "INSERT INTO posts (id, account, zone_id, zone_mode, reply_to, root, lang, created_at, level)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        &event.id()[..],
        &event.account()[..],
        post.zone,
        post.mode,
        post.reply_to,
        post.root,
        post.lang,
        event.created_at(),
        i16::from(level)
    )
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    // Las respuestas no van a los feeds: se leen con su hilo.
    if post.root.is_none() {
        sqlx::query!(
            "WITH RECURSIVE up AS (
               SELECT id, parent_id FROM zones WHERE id = $1
               UNION
               SELECT z.id, z.parent_id FROM zones z JOIN up ON z.id = up.parent_id
             )
             INSERT INTO post_zones (zone_id, created_at, post_id) SELECT id, $2, $3 FROM up",
            post.zone,
            event.created_at(),
            &event.id()[..]
        )
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    }
    Ok(true)
}

/// Lo que se proyecta de una publicación.
struct Post<'a> {
    zone: &'a str,
    mode: &'a str,
    lang: &'a str,
    reply_to: Option<Vec<u8>>,
    root: Option<Vec<u8>>,
}

impl<'a> Post<'a> {
    fn of(event: &'a Event) -> Option<Self> {
        let content = event.content();
        let zone = content.get("zone")?.as_object()?;
        let id = |name: &str| match content.get(name) {
            None => Some(None),
            Some(value) => hex::decode(value.as_str()?).ok().map(Some),
        };
        Some(Self {
            zone: zone.get("id")?.as_str()?,
            mode: zone.get("mode")?.as_str()?,
            lang: content.get("lang")?.as_str()?,
            reply_to: id("reply_to")?,
            root: id("root")?,
        })
    }
}
