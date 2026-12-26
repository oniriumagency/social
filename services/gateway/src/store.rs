//! Almacén de la ingesta en PostgreSQL (F1-T03): el estado que la validación consulta
//! (delegaciones y atestaciones) y la inserción idempotente de eventos.
//!
//! La validación del núcleo es síncrona y consulta un [`ValidationContext`]. Antes de
//! validar, la pasarela carga de la base solo lo que ese evento puede consultar (la
//! delegación de su firmante y la atestación de su cuenta en su instante) en un
//! [`MemoryContext`], y valida contra él.

use social_core::vectors::MemoryContext;
use social_core::{Attestation, DeviceGrant, Event, Json};
use sqlx::PgPool;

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

    // La atestación vigente en created_at; si se solapan, la más reciente.
    let attestation = sqlx::query!(
        r#"SELECT level, valid_from, expires_at FROM attestations
           WHERE account = $1 AND valid_from <= $2 AND $2 < expires_at
           ORDER BY valid_from DESC LIMIT 1"#,
        &l.account[..],
        l.created_at
    )
    .fetch_optional(pool)
    .await
    .map_err(|e| DbError::from_sqlx("E_DB", &e))?;
    if let Some(a) = attestation {
        let level = u8::try_from(a.level).map_err(|_| DbError {
            code: "E_DB",
            detail: "nivel de atestación fuera de rango".to_owned(),
        })?;
        ctx.attestations.insert(
            l.account,
            vec![Attestation {
                level,
                valid_from: a.valid_from,
                expires_at: a.expires_at,
            }],
        );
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

/// Guarda un evento validado con sus bytes exactos. Devuelve `false` si ya estaba
/// (la ingesta es idempotente por `id`).
pub async fn insert_event(pool: &PgPool, event: &Event, raw: &[u8]) -> Result<bool, DbError> {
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
    .fetch_optional(pool)
    .await
    .map_err(|e| DbError::from_sqlx("E_DB", &e))?;
    Ok(inserted.is_some())
}
