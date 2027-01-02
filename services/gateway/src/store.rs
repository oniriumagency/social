//! Almacén de la ingesta en PostgreSQL (F1-T03): el estado que la validación consulta
//! (delegaciones) y la inserción idempotente de eventos, con la proyección de las
//! publicaciones a los feeds de sus zonas (F1-T08), de los permisos de dispositivo (F1-T05), de
//! las republicaciones y del borrado (F1-T09), de los perfiles, «me gusta» y seguidos (F1-T10), y
//! de los reportes y la moderación (F1-T15).
//!
//! La validación del núcleo es síncrona y consulta un [`ValidationContext`]. Antes de
//! validar, la pasarela carga de la base solo lo que ese evento puede consultar (la
//! delegación de su firmante en su instante) en un [`MemoryContext`], y valida contra él.
//! El nivel de la cuenta no está en la base: lo da la lista pública ([`crate::levels`]).

use std::collections::BTreeMap;

use social_core::vectors::MemoryContext;
use social_core::{DeviceGrant, Event, Json};
use social_media::Digest;
use sqlx::{PgConnection, PgExecutor, PgPool};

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

/// Bytes exactos de un evento, si está, no se ha borrado ni ocultado y se puede enseñar a
/// cualquiera. No lo son a quién se sigue ni qué gusta (ADR-056), ni los reportes (`docs/06` §4):
/// el identificador se puede adivinar probando fechas.
pub async fn event(pool: &PgPool, id: &[u8; 32]) -> Result<Option<Vec<u8>>, DbError> {
    sqlx::query_scalar!(
        r#"SELECT raw AS "raw!" FROM events WHERE id = $1 AND deleted_at IS NULL
             AND kind NOT IN ('follow.set', 'reaction.set', 'report.create')
             AND NOT EXISTS (SELECT 1 FROM moderation m
                             WHERE m.target = events.id AND m.action = 'hide')"#,
        &id[..]
    )
    .fetch_optional(pool)
    .await
    .map_err(|e| DbError::from_sqlx("E_DB", &e))
}

/// Si el evento ya se guardó alguna vez, aunque después se borrara.
pub async fn known(pool: &PgPool, id: &[u8; 32]) -> Result<bool, DbError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM events WHERE id = $1) AS "known!""#,
        &id[..]
    )
    .fetch_one(pool)
    .await
    .map_err(|e| DbError::from_sqlx("E_DB", &e))
}

/// Qué pasó al guardar un evento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stored {
    /// Es nuevo.
    New,
    /// Ya estaba, porque la ingesta es idempotente por `id`, o hay uno más nuevo que lo reemplaza.
    Known,
    /// No se guardó: es una publicación en una zona que no está en el catálogo.
    ZoneUnknown,
    /// No se guardó: es una publicación con una imagen que no se ha subido.
    MediaMissing,
    /// No se guardó: responde, republica o borra algo que no está o que ya se borró.
    TargetUnknown,
    /// No se guardó: la respuesta dice ser de otra conversación.
    RootMismatch,
    /// No se guardó: quiere borrar algo de otra cuenta.
    NotAuthor,
    /// No se guardó: ya sigue a [`MAX_FOLLOWED`] cuentas.
    FollowLimit,
    /// No se guardó: la cuenta está suspendida.
    Suspended,
    /// No se guardó: usa una imagen bloqueada.
    MediaBlocked,
}

/// Cuentas que se pueden seguir a la vez: el feed de seguidos se arma al leerlo.
pub const MAX_FOLLOWED: i64 = 2000;
/// Segundos que dura una suspensión como mucho (`docs/05` §12).
pub const SUSPENSION_SECS: i64 = 180 * 86_400;

/// Guarda un evento validado con sus bytes exactos y lo que se deduce de él: los feeds de una
/// publicación, el permiso que da o quita, la republicación, el borrado, el perfil, el «me gusta», a
/// quién se sigue, el reporte o la moderación. O se guarda todo o nada. `level` es el nivel de la
/// cuenta en ese instante.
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
    if speaks(event) && suspended(&mut *tx, event.account(), event.created_at()).await? {
        return Ok(Stored::Suspended);
    }
    let done = match event.kind() {
        "post.create" => insert_post(&mut tx, event, level).await?,
        "post.repost" => insert_repost(&mut tx, event).await?,
        "post.delete" => delete(&mut tx, event).await?,
        "device.grant" => insert_grant(&mut tx, event).await?,
        "device.revoke" => revoke(&mut tx, event).await?,
        "account.profile" => set_profile(&mut tx, event).await?,
        "reaction.set" => set_reaction(&mut tx, event).await?,
        "follow.set" => set_follow(&mut tx, event).await?,
        "report.create" => insert_report(&mut tx, event).await?,
        "mod.action" => moderate(&mut tx, event).await?,
        _ => Stored::New,
    };
    if done != Stored::New {
        return Ok(done);
    }
    tx.commit().await.map_err(db)?;
    Ok(Stored::New)
}

/// Proyecta una publicación (`docs/06` §9), si su zona está en el catálogo y sus imágenes se
/// han subido.
async fn insert_post(
    tx: &mut PgConnection,
    event: &Event,
    level: Option<u8>,
) -> Result<Stored, DbError> {
    let db = |e: sqlx::Error| DbError::from_sqlx("E_DB", &e);
    // La validación ya exigió estos campos y el nivel.
    let (post, level) = Post::of(event).zip(level).ok_or_else(incomplete)?;
    let known = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM zones WHERE id = $1) AS "known!""#,
        post.zone
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    if !known {
        return Ok(Stored::ZoneUnknown);
    }
    if let Some(parent) = &post.reply_to {
        match lock_post(tx, parent).await? {
            None => return Ok(Stored::TargetUnknown),
            root if root != post.root => return Ok(Stored::RootMismatch),
            Some(_) => {}
        }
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
    if !post.media.is_empty() {
        // Quedan bloqueadas hasta el final: el borrado de huérfanas no se las puede llevar.
        let found = sqlx::query_scalar!(
            "SELECT cid FROM media WHERE cid = ANY($1) ORDER BY cid FOR KEY SHARE",
            &post.media
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        if !post.media.iter().all(|cid| found.contains(cid)) {
            return Ok(Stored::MediaMissing);
        }
        if media_blocked(&mut *tx, &post.media).await? {
            return Ok(Stored::MediaBlocked);
        }
        sqlx::query!(
            "INSERT INTO post_media (post_id, position, cid)
             SELECT $1, (n - 1)::smallint, cid FROM unnest($2::text[]) WITH ORDINALITY AS m (cid, n)",
            &event.id()[..],
            &post.media
        )
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    }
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
    Ok(Stored::New)
}

/// La raíz de la conversación de una publicación (ella misma, si no responde a nada), o nada si
/// no está, se borró o está oculta. Hasta que acabe la transacción, nadie la puede borrar.
async fn lock_post(tx: &mut PgConnection, id: &[u8]) -> Result<Option<Vec<u8>>, DbError> {
    let db = |e: sqlx::Error| DbError::from_sqlx("E_DB", &e);
    let root = sqlx::query_scalar!(
        r#"SELECT coalesce(root, id) AS "root!" FROM posts WHERE id = $1 FOR KEY SHARE"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?;
    // En otra consulta: si hubo que esperar a que alguien la ocultara, esta ya lo ve.
    let is_hidden = sqlx::query_scalar!(
        r#"SELECT EXISTS (
             SELECT 1 FROM moderation WHERE target = $1 AND action = 'hide'
           ) AS "hidden!""#,
        id
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    Ok(root.filter(|_| !is_hidden))
}

/// Anota una republicación. Solo se republican publicaciones, no otras republicaciones.
async fn insert_repost(tx: &mut PgConnection, event: &Event) -> Result<Stored, DbError> {
    let target = key_of(event.content(), "target").ok_or_else(incomplete)?;
    if lock_post(tx, &target).await?.is_none() {
        return Ok(Stored::TargetUnknown);
    }
    sqlx::query!(
        "INSERT INTO reposts (id, account, target, created_at) VALUES ($1, $2, $3, $4)",
        &event.id()[..],
        &event.account()[..],
        &target[..],
        event.created_at()
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| DbError::from_sqlx("E_DB", &e))?;
    Ok(Stored::New)
}

/// Borra una publicación o una republicación de la misma cuenta (`docs/06` §5, ADR-055).
///
/// Elimina el contenido y todo lo proyectado. Quedan la fila del evento, vacía, y este
/// `post.delete` como lápida. Las respuestas de otras personas no se tocan. Las imágenes que
/// nadie más use dejan de servirse, y su archivo se lo lleva la limpieza de huérfanas.
async fn delete(tx: &mut PgConnection, event: &Event) -> Result<Stored, DbError> {
    let db = |e: sqlx::Error| DbError::from_sqlx("E_DB", &e);
    let target = key_of(event.content(), "target").ok_or_else(incomplete)?;
    let Some(found) = sqlx::query!(
        "SELECT account, created_at, raw IS NULL AS \"gone!\" FROM events
         WHERE id = $1 AND kind IN ('post.create', 'post.repost') FOR UPDATE",
        &target[..]
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?
    else {
        return Ok(Stored::TargetUnknown);
    };
    if found.account != event.account() {
        return Ok(Stored::NotAuthor);
    }
    if found.gone {
        return Ok(Stored::TargetUnknown);
    }
    erase(tx, &target, found.created_at, event.id()).await?;
    Ok(Stored::New)
}

/// Elimina el contenido de una publicación o de una republicación, y todo lo proyectado. `by` es
/// el evento que lo pide, que queda en su lugar.
async fn erase(
    tx: &mut PgConnection,
    target: &[u8; 32],
    created_at: i64,
    by: &[u8; 32],
) -> Result<(), DbError> {
    let db = |e: sqlx::Error| DbError::from_sqlx("E_DB", &e);
    // Primero las imágenes, que citan la publicación.
    sqlx::query!("DELETE FROM post_media WHERE post_id = $1", &target[..])
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    sqlx::query!("DELETE FROM posts WHERE id = $1", &target[..])
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    // Con la lista de zonas usa el índice. Las retiradas del catálogo siguen en la tabla.
    sqlx::query!(
        "DELETE FROM post_zones
         WHERE zone_id = ANY(ARRAY(SELECT id FROM zones)) AND created_at = $1 AND post_id = $2",
        created_at,
        &target[..]
    )
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    sqlx::query!(
        "DELETE FROM reposts WHERE id = $1 OR target = $1",
        &target[..]
    )
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    // Los «me gusta» se van con sus eventos, que también dicen de quién son.
    let reactions = sqlx::query_scalar!(
        "DELETE FROM reactions WHERE target = $1 RETURNING event_id",
        &target[..]
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(db)?;
    sqlx::query!("DELETE FROM events WHERE id = ANY($1)", &reactions)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    sqlx::query!("DELETE FROM moderation WHERE target = $1", &target[..])
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    clear_reports(tx, target).await?;
    empty(tx, target, by).await
}

/// Vacía un evento. La fila se queda para que no se pueda volver a subir.
async fn empty(tx: &mut PgConnection, id: &[u8; 32], by: &[u8; 32]) -> Result<(), DbError> {
    sqlx::query!(
        "UPDATE events SET raw = NULL, deleted_at = now(), deleted_by = $2 WHERE id = $1",
        &id[..],
        &by[..]
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| DbError::from_sqlx("E_DB", &e))?;
    Ok(())
}

/// Guarda el permiso de un `device.grant` (ADR-052).
///
/// El resultado no depende del orden de llegada: una revocación que llegó antes también lo
/// alcanza, y de dos permisos del mismo segundo queda solo lo que dan los dos.
async fn insert_grant(tx: &mut PgConnection, event: &Event) -> Result<Stored, DbError> {
    let db = |e: sqlx::Error| DbError::from_sqlx("E_DB", &e);
    let device = key_of(event.content(), "device").ok_or_else(incomplete)?;
    let caps: Vec<String> = event
        .content()
        .get("caps")
        .and_then(Json::as_array)
        .map(|caps| caps.iter().filter_map(Json::as_str).map(str::to_owned))
        .ok_or_else(incomplete)?
        .collect();
    let expires_at = event
        .content()
        .get("expires_at")
        .and_then(Json::as_int)
        .ok_or_else(incomplete)?;
    lock_account(tx, "device_grants", event.account()).await?;
    // El reloj de la ingesta deja pocas: solo las fechadas después de un permiso reciente.
    let revocations = sqlx::query!(
        r#"SELECT raw AS "raw!", created_at FROM events
         WHERE account = $1 AND kind = 'device.revoke' AND created_at >= $2
         ORDER BY created_at"#,
        &event.account()[..],
        event.created_at()
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(db)?;
    let revoked_at = revocations.iter().find_map(|r| {
        let revoked = Json::parse(&r.raw).ok()?;
        let content = revoked.as_object()?.get("content")?.as_object()?;
        (key_of(content, "device")? == device).then_some(r.created_at)
    });
    sqlx::query!(
        "INSERT INTO device_grants AS g (account, device, caps, granted_at, expires_at, revoked_at)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (account, device, granted_at) DO UPDATE SET
           caps = ARRAY(SELECT unnest(g.caps) INTERSECT SELECT unnest(EXCLUDED.caps) ORDER BY 1),
           expires_at = LEAST(g.expires_at, EXCLUDED.expires_at)",
        &event.account()[..],
        &device[..],
        &caps,
        event.created_at(),
        expires_at,
        revoked_at
    )
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    Ok(Stored::New)
}

/// Aplica un `device.revoke` a todos los permisos de ese dispositivo hasta su instante
/// (incluido). Un permiso posterior lo autoriza de nuevo.
async fn revoke(tx: &mut PgConnection, event: &Event) -> Result<Stored, DbError> {
    let device = key_of(event.content(), "device").ok_or_else(incomplete)?;
    lock_account(tx, "device_grants", event.account()).await?;
    // LEAST no cuenta los nulos: queda la primera revocación.
    sqlx::query!(
        "UPDATE device_grants SET revoked_at = LEAST(revoked_at, $3)
         WHERE account = $1 AND device = $2 AND granted_at <= $3",
        &event.account()[..],
        &device[..],
        event.created_at()
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| DbError::from_sqlx("E_DB", &e))?;
    Ok(Stored::New)
}

/// Pone el perfil de una cuenta, si no hay otro más nuevo.
async fn set_profile(tx: &mut PgConnection, event: &Event) -> Result<Stored, DbError> {
    let db = |e: sqlx::Error| DbError::from_sqlx("E_DB", &e);
    lock_account(tx, event.kind(), event.account()).await?;
    let current = sqlx::query_as!(
        Current,
        "SELECT event_id, created_at FROM profiles WHERE account = $1",
        &event.account()[..]
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?;
    if current.as_ref().is_some_and(|c| c.wins(event)) {
        return Ok(Stored::Known);
    }
    let avatar = event.content().get("avatar").and_then(Json::as_str);
    if let Some(cid) = avatar {
        // Queda bloqueada hasta el final: el borrado de huérfanas no se la puede llevar.
        let found = sqlx::query_scalar!("SELECT cid FROM media WHERE cid = $1 FOR KEY SHARE", cid)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db)?;
        if found.is_none() {
            return Ok(Stored::MediaMissing);
        }
        if media_blocked(&mut *tx, &[cid.to_owned()]).await? {
            return Ok(Stored::MediaBlocked);
        }
    }
    sqlx::query!(
        "INSERT INTO profiles (account, event_id, avatar, created_at) VALUES ($1, $2, $3, $4)
         ON CONFLICT (account) DO UPDATE SET
           event_id = EXCLUDED.event_id, avatar = EXCLUDED.avatar, created_at = EXCLUDED.created_at",
        &event.account()[..],
        &event.id()[..],
        avatar,
        event.created_at()
    )
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    replace(tx, current).await
}

/// Pone o quita el «me gusta» de una cuenta en una publicación, si no hay otro más nuevo.
async fn set_reaction(tx: &mut PgConnection, event: &Event) -> Result<Stored, DbError> {
    let db = |e: sqlx::Error| DbError::from_sqlx("E_DB", &e);
    let target = key_of(event.content(), "target").ok_or_else(incomplete)?;
    let value = event.content().get("value").and_then(Json::as_str);
    let liked = value.ok_or_else(incomplete)? == "like";
    if lock_post(tx, &target).await?.is_none() {
        return Ok(Stored::TargetUnknown);
    }
    lock_account(tx, event.kind(), event.account()).await?;
    let current = sqlx::query_as!(
        Current,
        "SELECT event_id, created_at FROM reactions WHERE target = $1 AND account = $2",
        &target[..],
        &event.account()[..]
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?;
    if current.as_ref().is_some_and(|c| c.wins(event)) {
        return Ok(Stored::Known);
    }
    sqlx::query!(
        "INSERT INTO reactions (target, account, event_id, liked, created_at)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (target, account) DO UPDATE SET
           event_id = EXCLUDED.event_id, liked = EXCLUDED.liked, created_at = EXCLUDED.created_at",
        &target[..],
        &event.account()[..],
        &event.id()[..],
        liked,
        event.created_at()
    )
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    replace(tx, current).await
}

/// Sigue o deja de seguir a una cuenta, si no hay otro evento más nuevo.
async fn set_follow(tx: &mut PgConnection, event: &Event) -> Result<Stored, DbError> {
    let db = |e: sqlx::Error| DbError::from_sqlx("E_DB", &e);
    let followee = key_of(event.content(), "target_account").ok_or_else(incomplete)?;
    let following = match event.content().get("value") {
        // Seguirse a sí misma no cuenta.
        Some(Json::Bool(value)) => *value && followee != *event.account(),
        _ => return Err(incomplete()),
    };
    lock_account(tx, event.kind(), event.account()).await?;
    let current = sqlx::query_as!(
        Current,
        "SELECT event_id, since AS created_at FROM follows WHERE follower = $1 AND followee = $2",
        &event.account()[..],
        &followee[..]
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?;
    if current.as_ref().is_some_and(|c| c.wins(event)) {
        return Ok(Stored::Known);
    }
    if following {
        let others = sqlx::query_scalar!(
            r#"SELECT count(*) AS "n!" FROM follows
               WHERE follower = $1 AND following AND followee <> $2"#,
            &event.account()[..],
            &followee[..]
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
        if others >= MAX_FOLLOWED {
            return Ok(Stored::FollowLimit);
        }
    }
    sqlx::query!(
        "INSERT INTO follows (follower, followee, event_id, following, since)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (follower, followee) DO UPDATE SET
           event_id = EXCLUDED.event_id, following = EXCLUDED.following, since = EXCLUDED.since",
        &event.account()[..],
        &followee[..],
        &event.id()[..],
        following,
        event.created_at()
    )
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    replace(tx, current).await
}

/// Lo que no puede hacer una cuenta suspendida: decir algo nuevo. Sí puede borrar lo suyo, quitar
/// un «me gusta», reportar, y dar o quitar permisos a sus dispositivos.
fn speaks(event: &Event) -> bool {
    match event.kind() {
        "post.create" | "post.repost" | "account.profile" => true,
        "reaction.set" => event.content().get("value").and_then(Json::as_str) == Some("like"),
        _ => false,
    }
}

/// Si `account` está suspendida en el instante `at`.
pub(crate) async fn suspended(
    db: impl PgExecutor<'_>,
    account: &[u8; 32],
    at: i64,
) -> Result<bool, DbError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM moderation
                          WHERE target = $1 AND action = 'suspend' AND until > $2) AS "yes!""#,
        &account[..],
        at
    )
    .fetch_one(db)
    .await
    .map_err(|e| DbError::from_sqlx("E_DB", &e))
}

/// Si alguna de estas imágenes está bloqueada.
pub(crate) async fn media_blocked(
    db: impl PgExecutor<'_>,
    cids: &[String],
) -> Result<bool, DbError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM moderation WHERE cid = ANY($1)) AS "yes!""#,
        cids
    )
    .fetch_one(db)
    .await
    .map_err(|e| DbError::from_sqlx("E_DB", &e))
}

/// Anota un reporte de una publicación que se ve o de una cuenta conocida. De cada cuenta solo
/// queda el último sobre lo mismo.
async fn insert_report(tx: &mut PgConnection, event: &Event) -> Result<Stored, DbError> {
    let db = |e: sqlx::Error| DbError::from_sqlx("E_DB", &e);
    let target = key_of(event.content(), "target").ok_or_else(incomplete)?;
    let reason = event.content().get("reason").and_then(Json::as_str);
    let reason = reason.ok_or_else(incomplete)?;
    if lock_post(tx, &target).await?.is_none() && !is_account(tx, &target).await? {
        return Ok(Stored::TargetUnknown);
    }
    lock_account(tx, event.kind(), event.account()).await?;
    let current = sqlx::query_as!(
        Current,
        "SELECT event_id, created_at FROM reports WHERE target = $1 AND account = $2",
        &target[..],
        &event.account()[..]
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?;
    if current.as_ref().is_some_and(|c| c.wins(event)) {
        return Ok(Stored::Known);
    }
    sqlx::query!(
        "INSERT INTO reports (target, account, event_id, reason, created_at)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (target, account) DO UPDATE SET
           event_id = EXCLUDED.event_id, reason = EXCLUDED.reason, created_at = EXCLUDED.created_at",
        &target[..],
        &event.account()[..],
        &event.id()[..],
        reason,
        event.created_at()
    )
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    replace(tx, current).await
}

/// Si esa llave es de una cuenta que ha escrito algo aquí.
async fn is_account(tx: &mut PgConnection, key: &[u8; 32]) -> Result<bool, DbError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM events WHERE account = $1) AS "known!""#,
        &key[..]
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| DbError::from_sqlx("E_DB", &e))
}

/// Borra los reportes sobre algo que ya se atendió, con sus eventos, que dicen quién reportó.
pub(crate) async fn clear_reports(tx: &mut PgConnection, target: &[u8; 32]) -> Result<(), DbError> {
    let db = |e: sqlx::Error| DbError::from_sqlx("E_DB", &e);
    let events = sqlx::query_scalar!(
        "DELETE FROM reports WHERE target = $1 RETURNING event_id",
        &target[..]
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(db)?;
    sqlx::query!("DELETE FROM events WHERE id = ANY($1)", &events)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    Ok(())
}

/// Aplica una acción de un operador (`docs/10` §3, ADR-060). La validación ya comprobó su llave.
///
/// De cada cosa vale la acción más nueva, llegue cuando llegue. Retirar no se deshace.
async fn moderate(tx: &mut PgConnection, event: &Event) -> Result<Stored, DbError> {
    let db = |e: sqlx::Error| DbError::from_sqlx("E_DB", &e);
    let target = key_of(event.content(), "target").ok_or_else(incomplete)?;
    let action = event.content().get("action").and_then(Json::as_str);
    let action = action.ok_or_else(incomplete)?;
    // Un candado por cosa moderada: dos acciones a la vez van una detrás de otra.
    lock_account(tx, event.kind(), &target).await?;
    let fits = match action {
        "remove" => return remove(tx, &target, event).await,
        // Espera a los reportes y respuestas que ya la estaban mirando (`lock_post`).
        "hide" => sqlx::query_scalar!("SELECT id FROM posts WHERE id = $1 FOR UPDATE", &target[..])
            .fetch_optional(&mut *tx)
            .await
            .map_err(db)?
            .is_some(),
        "suspend" => is_account(tx, &target).await?,
        // Se puede bloquear una imagen antes de que nadie la suba.
        "block_media" => true,
        _ => sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM moderation WHERE target = $1) AS "known!""#,
            &target[..]
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?,
    };
    if !fits {
        return Ok(Stored::TargetUnknown);
    }
    let cid = (action == "block_media").then(|| Digest::from_bytes(target).cid());
    let until = (action == "suspend").then(|| event.created_at().saturating_add(SUSPENSION_SECS));
    sqlx::query!(
        "INSERT INTO moderation AS m (target, event_id, action, cid, until, created_at)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (target) DO UPDATE SET
           event_id = EXCLUDED.event_id, action = EXCLUDED.action, cid = EXCLUDED.cid,
           until = EXCLUDED.until, created_at = EXCLUDED.created_at
         WHERE (m.created_at, m.event_id) < (EXCLUDED.created_at, EXCLUDED.event_id)",
        &target[..],
        &event.id()[..],
        action,
        cid,
        until,
        event.created_at()
    )
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    clear_reports(tx, &target).await?;
    Ok(Stored::New)
}

/// Elimina el contenido de una publicación o del perfil actual de una cuenta.
async fn remove(
    tx: &mut PgConnection,
    target: &[u8; 32],
    event: &Event,
) -> Result<Stored, DbError> {
    let db = |e: sqlx::Error| DbError::from_sqlx("E_DB", &e);
    let Some(found) = sqlx::query!(
        "SELECT kind, created_at FROM events
         WHERE id = $1 AND kind IN ('post.create', 'account.profile') AND deleted_at IS NULL
         FOR UPDATE",
        &target[..]
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?
    else {
        return Ok(Stored::TargetUnknown);
    };
    if found.kind == "post.create" {
        erase(tx, target, found.created_at, event.id()).await?;
    } else {
        sqlx::query!("DELETE FROM profiles WHERE event_id = $1", &target[..])
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        empty(tx, target, event.id()).await?;
    }
    Ok(Stored::New)
}

/// El evento reemplazable que vale ahora.
struct Current {
    event_id: Vec<u8>,
    created_at: i64,
}

impl Current {
    /// Gana el más nuevo y, en el mismo segundo, el de `id` mayor: así no depende del orden de
    /// llegada (`docs/06` §4).
    fn wins(&self, event: &Event) -> bool {
        (self.created_at, &self.event_id[..]) > (event.created_at(), &event.id()[..])
    }
}

/// Borra el evento que se acaba de reemplazar: no queda historial.
async fn replace(tx: &mut PgConnection, old: Option<Current>) -> Result<Stored, DbError> {
    if let Some(old) = old {
        sqlx::query!("DELETE FROM events WHERE id = $1", old.event_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| DbError::from_sqlx("E_DB", &e))?;
    }
    Ok(Stored::New)
}

/// Dos eventos de la misma cuenta que tocan lo mismo y llegan a la vez van uno detrás de otro:
/// si no, ninguno vería al otro. Un permiso quedaría sin revocar, o un perfil viejo ganaría al
/// nuevo. Dura lo que la transacción.
async fn lock_account(
    tx: &mut PgConnection,
    what: &str,
    account: &[u8; 32],
) -> Result<(), DbError> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtext($1), hashtext(encode($2, 'hex')))",
        what,
        &account[..]
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| DbError::from_sqlx("E_DB", &e))?;
    Ok(())
}

/// Una llave o un identificador del contenido de un evento.
fn key_of(content: &BTreeMap<String, Json>, name: &str) -> Option<[u8; 32]> {
    let mut key = [0u8; 32];
    hex::decode_to_slice(content.get(name)?.as_str()?, &mut key).ok()?;
    Some(key)
}

/// La validación ya exigió esos campos: que falten es un fallo nuestro.
fn incomplete() -> DbError {
    DbError {
        code: "E_INTERNAL",
        detail: "a un evento válido le faltan datos".to_owned(),
    }
}

/// Lo que se proyecta de una publicación.
struct Post<'a> {
    zone: &'a str,
    mode: &'a str,
    lang: &'a str,
    reply_to: Option<Vec<u8>>,
    root: Option<Vec<u8>>,
    media: Vec<String>,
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
            media: match content.get("media") {
                None => Vec::new(),
                Some(list) => list
                    .as_array()?
                    .iter()
                    .map(|cid| cid.as_str().map(str::to_owned))
                    .collect::<Option<_>>()?,
            },
        })
    }
}
