//! Lectura y escritura de la lista dentro de una transacción que ya tiene el candado.

use std::collections::BTreeMap;

use social_core::list::{
    AccountRecord, Body, Cut, Entry, Group, INVITE_TRIAL, ListContext, Rotate, RotationRecord,
    WitnessSet, check_cancel, check_entry,
};
use sqlx::postgres::PgConnection;
use sqlx::{Connection, PgPool, Postgres, Row, Transaction};

use crate::registry::Genesis;
use crate::{RegistryError, RuleCode};

pub type Id = [u8; 32];

pub fn id32(bytes: &[u8]) -> Result<Id, RegistryError> {
    bytes
        .try_into()
        .map_err(|_| RegistryError::Corrupt("identificador"))
}

/// Contexto del núcleo: llaves del software y conjuntos de testigos conocidos.
#[derive(Debug, Clone)]
pub struct Sets {
    genesis: Genesis,
    sets: BTreeMap<i64, Vec<Id>>,
}

impl Sets {
    /// Número del conjunto vigente.
    pub fn current(&self) -> i64 {
        self.sets.last_key_value().map_or(1, |(n, _)| *n)
    }
}

impl ListContext for Sets {
    fn invite_root_key(&self) -> Id {
        self.genesis.invite_root_key
    }
    fn emergency_key(&self) -> Id {
        self.genesis.emergency_key
    }
    fn witness_set(&self, number: i64) -> Option<Vec<Id>> {
        self.sets.get(&number).cloned()
    }
}

/// Abre una transacción de escritura con el candado de la lista.
pub async fn begin(pool: &PgPool) -> Result<Transaction<'static, Postgres>, RegistryError> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT only_row FROM list_lock FOR UPDATE")
        .fetch_one(&mut *tx)
        .await?;
    Ok(tx)
}

/// Abre una transacción de solo lectura con una foto fija de la lista.
pub async fn snapshot(conn: &mut PgConnection) -> Result<Transaction<'_, Postgres>, RegistryError> {
    let mut tx = conn.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await?;
    Ok(tx)
}

pub async fn load_sets(conn: &mut PgConnection, genesis: &Genesis) -> Result<Sets, RegistryError> {
    let mut sets = BTreeMap::from([(1, genesis.witnesses.clone())]);
    for row in sqlx::query("SELECT number, witnesses FROM witness_sets ORDER BY number")
        .fetch_all(conn)
        .await?
    {
        let keys: Vec<Vec<u8>> = row.try_get("witnesses")?;
        let keys = keys.iter().map(|k| id32(k)).collect::<Result<_, _>>()?;
        sets.insert(row.try_get("number")?, keys);
    }
    Ok(Sets {
        genesis: genesis.clone(),
        sets,
    })
}

pub async fn raw_entry(conn: &mut PgConnection, id: &Id) -> Result<Option<Vec<u8>>, RegistryError> {
    Ok(sqlx::query_scalar("SELECT raw FROM entries WHERE id = $1")
        .bind(&id[..])
        .fetch_optional(conn)
        .await?)
}

/// Bytes del cambio de testigos `number`.
pub async fn raw_witness_set(
    conn: &mut PgConnection,
    number: i64,
) -> Result<Option<Vec<u8>>, RegistryError> {
    Ok(
        sqlx::query_scalar("SELECT raw FROM witness_sets WHERE number = $1")
            .bind(number)
            .fetch_optional(conn)
            .await?,
    )
}

/// Identificadores de todo lo confirmado, en orden. No incluye los cambios de testigos.
pub async fn confirmed_ids(conn: &mut PgConnection) -> Result<Vec<Id>, RegistryError> {
    let ids: Vec<Vec<u8>> = sqlx::query_scalar("SELECT id FROM entries ORDER BY id")
        .fetch_all(conn)
        .await?;
    ids.iter().map(|id| id32(id)).collect()
}

/// Corte guardado, por identificador.
pub async fn cut(
    conn: &mut PgConnection,
    sets: &Sets,
    id: &Id,
) -> Result<Option<Cut>, RegistryError> {
    let Some(raw) = raw_entry(conn, id).await? else {
        return Ok(None);
    };
    match check_entry(&raw, sets)?.body() {
        Body::Cut(c) => Ok(Some(c.clone())),
        _ => Ok(None),
    }
}

/// Identificador del corte `number` de un grupo, o del último si es `None`.
pub async fn cut_id(
    conn: &mut PgConnection,
    group: Group,
    number: Option<i64>,
) -> Result<Option<Id>, RegistryError> {
    let id: Option<Vec<u8>> = sqlx::query_scalar(
        "SELECT entry_id FROM cuts WHERE group_name = $1 AND ($2::bigint IS NULL OR number = $2)
         ORDER BY number DESC, entry_id LIMIT 1",
    )
    .bind(group.as_str())
    .bind(number)
    .fetch_optional(conn)
    .await?;
    id.map(|id| id32(&id)).transpose()
}

/// Compromisos que pertenecen a un grupo en un instante (`docs/06` §11.5), en orden.
pub async fn members(
    conn: &mut PgConnection,
    group: Group,
    at: i64,
) -> Result<Vec<Id>, RegistryError> {
    // Las inscripciones de la alfa son todas por invitación.
    let (since, direct) = match group {
        Group::Level1 => (0, false),
        Group::Level2 => (at.saturating_sub(INVITE_TRIAL).saturating_add(1), false),
        Group::Inviters => (0, true),
        // Ningún método de la alfa da el nivel 3 todavía.
        Group::Level3 => return Ok(Vec::new()),
    };
    let list: Vec<Vec<u8>> = sqlx::query_scalar(
        "SELECT DISTINCT commitment FROM enrollments
         WHERE valid_from <= $1 AND valid_from >= $2 AND (direct OR NOT $3)
         ORDER BY commitment",
    )
    .bind(at)
    .bind(since)
    .bind(direct)
    .fetch_all(conn)
    .await?;
    list.iter().map(|c| id32(c)).collect()
}

/// Cambio de llave guardado, por identificador.
pub async fn rotation(
    conn: &mut PgConnection,
    sets: &Sets,
    id: &Id,
) -> Result<Option<Rotate>, RegistryError> {
    let Some(raw) = raw_entry(conn, id).await? else {
        return Ok(None);
    };
    match check_entry(&raw, sets)?.body() {
        Body::Rotate(r) => Ok(Some(r.clone())),
        _ => Ok(None),
    }
}

pub async fn is_cancelled(conn: &mut PgConnection, rotate: &Id) -> Result<bool, RegistryError> {
    Ok(
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM rotation_cancels WHERE rotate_id = $1)")
            .bind(&rotate[..])
            .fetch_one(conn)
            .await?,
    )
}

/// Cambios de llave sin cancelar que llevan a `account`, también a través de otras llaves, y
/// los que la retiran.
pub async fn rotations_of(
    conn: &mut PgConnection,
    account: &Id,
) -> Result<Vec<(Id, RotationRecord)>, RegistryError> {
    let mut out = Vec::new();
    let mut seen = vec![*account];
    let mut pending = vec![*account];
    while let Some(key) = pending.pop() {
        // Hacia atrás desde `account`; de ella misma interesan también los que la retiran.
        let rows = sqlx::query(
            "SELECT entry_id, account, new_account, effective_at FROM rotations r
             WHERE (new_account = $1 OR ($2 AND account = $1))
               AND NOT EXISTS (SELECT 1 FROM rotation_cancels c WHERE c.rotate_id = r.entry_id)
             ORDER BY entry_id",
        )
        .bind(&key[..])
        .bind(key == *account)
        .fetch_all(&mut *conn)
        .await?;
        for row in rows {
            let from = id32(row.try_get("account")?)?;
            let new_account = id32(row.try_get("new_account")?)?;
            let record = RotationRecord {
                account: from,
                new_account,
                effective_at: row.try_get("effective_at")?,
            };
            out.push((id32(row.try_get("entry_id")?)?, record));
            if new_account == key && !seen.contains(&from) {
                seen.push(from);
                pending.push(from);
            }
        }
    }
    Ok(out)
}

/// Entradas de cuenta confirmadas de estas llaves.
pub async fn account_records(
    conn: &mut PgConnection,
    accounts: &[Id],
) -> Result<Vec<(Id, AccountRecord)>, RegistryError> {
    let keys: Vec<Vec<u8>> = accounts.iter().map(|a| a.to_vec()).collect();
    sqlx::query(
        "SELECT entry_id, account, level, valid_from, level_until, valid_until FROM account_entries
         WHERE account = ANY($1)",
    )
    .bind(keys)
    .fetch_all(conn)
    .await?
    .iter()
    .map(|row| {
        let record = AccountRecord {
            account: id32(row.try_get("account")?)?,
            level: u8::try_from(row.try_get::<i16, _>("level")?)
                .map_err(|_| RegistryError::Corrupt("nivel"))?,
            valid_from: row.try_get("valid_from")?,
            level_until: row.try_get("level_until")?,
            valid_until: row.try_get("valid_until")?,
        };
        Ok((id32(row.try_get("entry_id")?)?, record))
    })
    .collect()
}

/// Lo que ocupa una entrada en `claims`.
#[derive(Debug, Clone, Copy)]
pub enum Slot<'a> {
    /// Código de una inscripción → entrada.
    EnrollCode(&'a Id),
    /// Compromiso inscrito por invitación → entrada.
    Commitment(&'a Id),
    /// Código de cuenta → llave.
    AccountCode(&'a Id),
    /// Llave y época → código.
    AccountEpoch(&'a Id, i64),
    /// Llave → `valid_from` de su última entrada.
    Last(&'a Id),
    /// Llave que ya apareció en la lista → entrada.
    KeyUsed(&'a Id),
    /// Llave que pidió retirarse → entrada `rotate`.
    Rotating(&'a Id),
    /// Grupo y número → corte.
    Cut(Group, i64),
    /// Número → cambio de testigos.
    WitnessSet(i64),
    /// Entrada que este testigo ya firmó.
    Signed(&'a Id),
}

impl Slot<'_> {
    /// Lo confirmado y lo que solo está firmado van aparte: así lo confirmado es igual en
    /// todos los nodos.
    fn bytes(self, confirmed: bool) -> Vec<u8> {
        let (tag, a, b): (u8, &[u8], i64) = match self {
            Self::EnrollCode(c) => (1, c, 0),
            Self::Commitment(c) => (2, c, 0),
            Self::AccountCode(c) => (3, c, 0),
            Self::AccountEpoch(k, epoch) => (4, k, epoch),
            Self::Last(k) => (5, k, 0),
            Self::KeyUsed(k) => (6, k, 0),
            Self::Rotating(k) => (7, k, 0),
            Self::Cut(group, n) => (8, group.as_str().as_bytes(), n),
            Self::WitnessSet(n) => (9, &[], n),
            Self::Signed(id) => (10, id, 0),
        };
        let tag = if confirmed { tag } else { tag | 0x80 };
        [&[tag], a, &b.to_be_bytes()].concat()
    }
}

/// Lo que ocupa una ranura: primero lo confirmado y después lo que este testigo firmó.
pub async fn claims(
    conn: &mut PgConnection,
    slot: Slot<'_>,
) -> Result<Vec<Vec<u8>>, RegistryError> {
    Ok(
        sqlx::query_scalar("SELECT value FROM claims WHERE slot = ANY($1) ORDER BY slot")
            .bind([slot.bytes(true), slot.bytes(false)])
            .fetch_all(conn)
            .await?,
    )
}

/// Quién ocupa una ranura. Lo confirmado manda sobre lo que solo firmó este testigo.
pub async fn claim(
    conn: &mut PgConnection,
    slot: Slot<'_>,
) -> Result<Option<Vec<u8>>, RegistryError> {
    Ok(claims(conn, slot).await?.into_iter().next())
}

/// `valid_from` de la última entrada firmada o confirmada de una llave.
pub async fn last_valid_from(
    conn: &mut PgConnection,
    account: &Id,
) -> Result<Option<i64>, RegistryError> {
    let mut last = None;
    for v in claims(conn, Slot::Last(account)).await? {
        let v = v
            .as_slice()
            .try_into()
            .map_err(|_| RegistryError::Corrupt("claims"))?;
        last = last.max(Some(i64::from_be_bytes(v)));
    }
    Ok(last)
}

/// Anota lo que ocupa una entrada confirmada, o una que este testigo va a firmar.
///
/// Dos entradas confirmadas solo se contradicen si más de dos tercios de los testigos
/// hicieron trampa. Las dos se conservan, porque delatan a quien las firmó, y la ranura es
/// de la menor: no depende del orden en que lleguen (`docs/06` §11.4).
pub async fn put_claims(
    conn: &mut PgConnection,
    entry: &Entry,
    confirmed: bool,
) -> Result<(), RegistryError> {
    let id = entry.id();
    let slots: Vec<(Slot<'_>, Vec<u8>)> = match entry.body() {
        Body::EnrollInviteRoot(e) => vec![
            (Slot::EnrollCode(&e.code), id.to_vec()),
            (Slot::Commitment(&e.commitment), id.to_vec()),
        ],
        Body::EnrollInvite(e) => vec![
            (Slot::EnrollCode(&e.code), id.to_vec()),
            (Slot::Commitment(&e.commitment), id.to_vec()),
        ],
        Body::Account(a) => vec![
            (Slot::AccountCode(&a.code), a.account.to_vec()),
            (Slot::AccountEpoch(&a.account, a.epoch), a.code.to_vec()),
            (Slot::Last(&a.account), a.valid_from.to_be_bytes().to_vec()),
            (Slot::KeyUsed(&a.account), id.to_vec()),
        ],
        Body::Rotate(r) => vec![
            (Slot::Rotating(&r.account), id.to_vec()),
            (Slot::KeyUsed(&r.new_account), id.to_vec()),
        ],
        Body::Cut(c) => vec![(Slot::Cut(c.group, c.number), id.to_vec())],
        Body::WitnessSet(w) => vec![(Slot::WitnessSet(w.number), id.to_vec())],
        _ => vec![],
    };
    for (slot, value) in slots {
        sqlx::query(
            "INSERT INTO claims (slot, value) VALUES ($1, $2)
             ON CONFLICT (slot) DO UPDATE SET value = CASE
               WHEN $3 THEN GREATEST(claims.value, EXCLUDED.value)
               WHEN $4 THEN LEAST(claims.value, EXCLUDED.value)
               ELSE EXCLUDED.value END",
        )
        .bind(slot.bytes(confirmed))
        .bind(value)
        .bind(matches!(slot, Slot::Last(_)))
        .bind(confirmed)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

pub async fn is_signed(conn: &mut PgConnection, id: &Id) -> Result<bool, RegistryError> {
    Ok(claim(conn, Slot::Signed(id)).await?.is_some())
}

pub async fn mark_signed(conn: &mut PgConnection, id: &Id) -> Result<(), RegistryError> {
    sqlx::query("INSERT INTO claims (slot, value) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(Slot::Signed(id).bytes(false))
        .bind(&id[..])
        .execute(conn)
        .await?;
    Ok(())
}

/// Hay otro cambio de esta llave confirmado y sin cancelar.
pub async fn has_other_rotation(
    conn: &mut PgConnection,
    account: &Id,
    id: &Id,
) -> Result<bool, RegistryError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM rotations r WHERE account = $1 AND entry_id <> $2
           AND NOT EXISTS (SELECT 1 FROM rotation_cancels c WHERE c.rotate_id = r.entry_id))",
    )
    .bind(&account[..])
    .bind(&id[..])
    .fetch_one(conn)
    .await?)
}

/// Descarta los conjuntos desde `number` con lo que confirmaron, y las entradas que no están
/// en `ids`.
pub async fn discard_from(
    conn: &mut PgConnection,
    number: i64,
    ids: &[Id],
) -> Result<(), RegistryError> {
    sqlx::query("DELETE FROM entries WHERE NOT (id = ANY($1)) OR set_number >= $2")
        .bind(byte_vecs(ids))
        .bind(number)
        .execute(&mut *conn)
        .await?;
    sqlx::query("DELETE FROM witness_sets WHERE number >= $1")
        .bind(number)
        .execute(conn)
        .await?;
    Ok(())
}

fn byte_vecs(ids: &[Id]) -> Vec<Vec<u8>> {
    ids.iter().map(|id| id.to_vec()).collect()
}

/// Exige tener todo `ids`, confirmado por conjuntos anteriores a `number`.
pub async fn require_all(
    conn: &mut PgConnection,
    number: i64,
    ids: &[Id],
) -> Result<(), RegistryError> {
    let have: i64 =
        sqlx::query_scalar("SELECT count(*) FROM entries WHERE id = ANY($1) AND set_number < $2")
            .bind(byte_vecs(ids))
            .bind(number)
            .fetch_one(conn)
            .await?;
    if usize::try_from(have) != Ok(ids.len()) {
        return Err(RuleCode::ListIncomplete.into());
    }
    Ok(())
}

/// Identificadores confirmados por conjuntos anteriores a `below`, en orden y después de
/// `after`.
pub async fn ids_page(
    conn: &mut PgConnection,
    below: i64,
    after: &Id,
    limit: i64,
) -> Result<Vec<Id>, RegistryError> {
    let ids: Vec<Vec<u8>> = sqlx::query_scalar(
        "SELECT id FROM entries WHERE set_number < $1 AND id > $2 ORDER BY id LIMIT $3",
    )
    .bind(below)
    .bind(&after[..])
    .bind(limit)
    .fetch_all(conn)
    .await?;
    ids.iter().map(|id| id32(id)).collect()
}

/// De `ids`, los que no están ni guardados ni en espera, confirmados por un conjunto
/// anterior a `below`.
pub async fn missing(
    conn: &mut PgConnection,
    ids: &[Id],
    below: i64,
) -> Result<Vec<Id>, RegistryError> {
    let ids: Vec<Vec<u8>> = sqlx::query_scalar(
        "SELECT w.id FROM unnest($1::bytea[]) AS w(id)
         WHERE NOT EXISTS (SELECT 1 FROM entries e WHERE e.id = w.id AND e.set_number < $2)
           AND NOT EXISTS (SELECT 1 FROM staged s WHERE s.id = w.id AND s.set_number < $2)
         ORDER BY w.id",
    )
    .bind(byte_vecs(ids))
    .bind(below)
    .fetch_all(conn)
    .await?;
    ids.iter().map(|id| id32(id)).collect()
}

/// Deja una entrada confirmada en espera.
pub async fn stage(
    conn: &mut PgConnection,
    entry: &Entry,
    raw: &[u8],
) -> Result<(), RegistryError> {
    let set = entry
        .confirmation()
        .ok_or(RegistryError::Corrupt("entrada sin confirmar"))?
        .set;
    // Toda entrada cita solo cosas de horas anteriores, salvo una cancelación, y un corte
    // incluye las inscripciones de su misma hora.
    let (at, step): (i64, i16) = match entry.body() {
        Body::EnrollInviteRoot(e) => (e.valid_from, 0),
        Body::EnrollInvite(e) => (e.valid_from, 0),
        Body::Account(a) => (a.valid_from, 0),
        Body::Rotate(r) => (r.effective_at, 0),
        Body::Cut(c) => (c.as_of, 1),
        Body::RotateCancel(_) => (i64::MAX, 0),
        _ => return Err(RuleCode::ClassNotAccepted.into()),
    };
    sqlx::query(
        "INSERT INTO staged (id, set_number, at, step, raw) VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (id) DO UPDATE SET set_number = EXCLUDED.set_number, raw = EXCLUDED.raw
         WHERE staged.set_number > EXCLUDED.set_number",
    )
    .bind(&entry.id()[..])
    .bind(set)
    .bind(at)
    .bind(step)
    .bind(raw)
    .execute(conn)
    .await?;
    Ok(())
}

/// Lo que está en espera, en el orden en que se puede guardar.
pub async fn staged_ids(conn: &mut PgConnection) -> Result<Vec<Id>, RegistryError> {
    let ids: Vec<Vec<u8>> = sqlx::query_scalar("SELECT id FROM staged ORDER BY at, step, id")
        .fetch_all(conn)
        .await?;
    ids.iter().map(|id| id32(id)).collect()
}

pub async fn raw_staged(
    conn: &mut PgConnection,
    id: &Id,
) -> Result<Option<Vec<u8>>, RegistryError> {
    Ok(sqlx::query_scalar("SELECT raw FROM staged WHERE id = $1")
        .bind(&id[..])
        .fetch_optional(conn)
        .await?)
}

/// Quita una entrada de la espera, o todas.
pub async fn unstage(conn: &mut PgConnection, id: Option<&Id>) -> Result<(), RegistryError> {
    sqlx::query("DELETE FROM staged WHERE $1::bytea IS NULL OR id = $1")
        .bind(id.map(|id| id.to_vec()))
        .execute(conn)
        .await?;
    Ok(())
}

pub async fn insert_witness_set(
    conn: &mut PgConnection,
    id: &Id,
    set: &WitnessSet,
    raw: &[u8],
) -> Result<(), RegistryError> {
    let keys: Vec<Vec<u8>> = set.witnesses.iter().map(|w| w.to_vec()).collect();
    sqlx::query("INSERT INTO witness_sets (number, id, witnesses, raw) VALUES ($1, $2, $3, $4)")
        .bind(set.number)
        .bind(&id[..])
        .bind(keys)
        .bind(raw)
        .execute(conn)
        .await?;
    Ok(())
}

/// Rehace `claims` desde lo confirmado: olvida lo firmado que no llegó a confirmarse.
pub async fn rebuild_claims(conn: &mut PgConnection, sets: &Sets) -> Result<(), RegistryError> {
    sqlx::query("DELETE FROM claims")
        .execute(&mut *conn)
        .await?;
    // De una en una: un corte puede ocupar 8 MiB.
    for id in confirmed_ids(conn).await? {
        let raw = raw_entry(conn, &id)
            .await?
            .ok_or(RegistryError::Corrupt("entrada"))?;
        put_claims(conn, &check_entry(&raw, sets)?, true).await?;
    }
    Ok(())
}

/// Guarda una entrada confirmada y lo que se consulta de ella.
pub async fn insert(
    conn: &mut PgConnection,
    sets: &Sets,
    entry: &Entry,
    raw: &[u8],
) -> Result<(), RegistryError> {
    let set = entry
        .confirmation()
        .ok_or(RegistryError::Corrupt("entrada sin confirmar"))?
        .set;
    let id = &entry.id()[..];
    sqlx::query("INSERT INTO entries (id, set_number, raw) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(set)
        .bind(raw)
        .execute(&mut *conn)
        .await?;
    match entry.body() {
        Body::EnrollInviteRoot(e) => {
            insert_enrollment(conn, id, &e.commitment, true, e.valid_from).await?;
        }
        Body::EnrollInvite(e) => {
            insert_enrollment(conn, id, &e.commitment, false, e.valid_from).await?;
        }
        Body::Cut(c) => {
            sqlx::query("INSERT INTO cuts (entry_id, group_name, number) VALUES ($1, $2, $3)")
                .bind(id)
                .bind(c.group.as_str())
                .bind(c.number)
                .execute(&mut *conn)
                .await?;
        }
        Body::Account(a) => {
            sqlx::query(
                "INSERT INTO account_entries
                   (entry_id, account, level, valid_from, level_until, valid_until)
                 VALUES ($1, $2, $3, $4, $5, $6)",
            )
            .bind(id)
            .bind(&a.account[..])
            .bind(i16::from(a.level))
            .bind(a.valid_from)
            .bind(a.level_until)
            .bind(a.valid_until)
            .execute(&mut *conn)
            .await?;
        }
        Body::Rotate(r) => {
            sqlx::query(
                "INSERT INTO rotations (entry_id, account, new_account, effective_at)
                 VALUES ($1, $2, $3, $4)",
            )
            .bind(id)
            .bind(&r.account[..])
            .bind(&r.new_account[..])
            .bind(r.effective_at)
            .execute(&mut *conn)
            .await?;
        }
        Body::RotateCancel(c) => {
            let rotate = rotation(conn, sets, &c.rotate)
                .await?
                .ok_or(RuleCode::ListIncomplete)?;
            check_cancel(&c.rotate, &rotate, c)?;
            sqlx::query("INSERT INTO rotation_cancels (entry_id, rotate_id) VALUES ($1, $2)")
                .bind(id)
                .bind(&c.rotate[..])
                .execute(&mut *conn)
                .await?;
        }
        _ => return Err(RuleCode::ClassNotAccepted.into()),
    }
    put_claims(conn, entry, true).await
}

async fn insert_enrollment(
    conn: &mut PgConnection,
    id: &[u8],
    commitment: &Id,
    direct: bool,
    valid_from: i64,
) -> Result<(), RegistryError> {
    sqlx::query(
        "INSERT INTO enrollments (entry_id, commitment, direct, valid_from)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(id)
    .bind(&commitment[..])
    .bind(direct)
    .bind(valid_from)
    .execute(conn)
    .await?;
    Ok(())
}
