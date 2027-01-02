//! Reglas de `docs/06` §11.4 que necesitan la lista entera.

use std::sync::Arc;

use social_core::ErrorCode;
use social_core::list::{
    Account, Body, Cut, EPOCH, Entry, RotationRecord, check_account_cut, check_cancel,
    check_cut_successor, check_invite_cut,
};
use sqlx::postgres::PgConnection;

use crate::error::core_error;
use crate::store::{self, Id, Sets, Slot};
use crate::{ProofSystem, RegistryError, RuleCode, proofs};

/// Comprueba la prueba de una entrada contra el corte que cita, y la raíz y la continuidad
/// de un corte. La aplica todo nodo. Devuelve el corte citado, si lo hay.
///
/// Una cuenta ya vencida puede llegar sin prueba, porque los nodos pueden borrarla (ADR-030),
/// salvo a un testigo que va a firmar (`signing`). En lo demás, sin prueba las firmas de los testigos no
/// bastan: si bastaran, podrían inventar cuentas.
///
/// `proven` es la raíz contra la que ya se comprobó esta misma entrada, si se hizo antes de
/// poner el candado de la lista.
pub async fn check_proof(
    conn: &mut PgConnection,
    sets: &Sets,
    system: &Arc<dyn ProofSystem>,
    entry: &Entry,
    now: i64,
    signing: bool,
    proven: Option<Id>,
) -> Result<Option<(Id, Cut)>, RegistryError> {
    if let Body::Cut(c) = entry.body() {
        if proven != Some(c.root) && proofs::root(system, &c.commitments).await != Some(c.root) {
            return Err(RuleCode::ProofInvalid.into());
        }
        check_cut(conn, sets, c).await?;
        return Ok(None);
    }
    let Some(statement) = entry.proof_statement() else {
        return Ok(None);
    };
    let cut = store::cut(conn, sets, &statement.cut)
        .await?
        .ok_or(RuleCode::ListIncomplete)?;
    if cut.group != statement.group {
        return Err(core_error(ErrorCode::CutGroup, "cut: es de otro grupo").into());
    }
    match entry.proof() {
        Some(_) if proven == Some(cut.root) => {}
        Some(proof) => {
            if !proofs::verify(system, statement.clone(), cut.root, proof).await {
                return Err(RuleCode::ProofInvalid.into());
            }
        }
        None if !signing && matches!(entry.body(), Body::Account(a) if a.valid_until <= now) => {}
        None => return Err(RuleCode::ProofMissing.into()),
    }
    Ok(Some((statement.cut, cut)))
}

async fn check_cut(conn: &mut PgConnection, sets: &Sets, c: &Cut) -> Result<(), RegistryError> {
    let members = store::members(conn, c.group, c.as_of).await?;
    let is_current = |id: &Id| members.binary_search(id).is_ok();
    let Some(prev_id) = c.prev else {
        if c.commitments.iter().all(is_current) {
            return Ok(());
        }
        return Err(core_error(
            ErrorCode::CutContinuity,
            "incluye un compromiso sin inscripción vigente",
        )
        .into());
    };
    let prev = store::cut(conn, sets, &prev_id)
        .await?
        .ok_or(RuleCode::ListIncomplete)?;
    Ok(check_cut_successor(&prev_id, &prev, c, &is_current)?)
}

/// Lo que comprueba un testigo antes de firmar, además de la prueba y la hora de llegada.
pub async fn check_before_signing(
    conn: &mut PgConnection,
    sets: &Sets,
    entry: &Entry,
    cut: Option<(Id, Cut)>,
    now: i64,
) -> Result<(), RegistryError> {
    // Tras firmar un cambio de testigos, este conjunto ya no firma nada más.
    free_or_same(conn, Slot::WitnessSet(sets.current() + 1), entry.id())
        .await
        .map_err(|e| match e {
            RegistryError::Rule(_) => RuleCode::WitnessSetRetired.into(),
            other => other,
        })?;
    if let Some((id, cut)) = &cut {
        if let Body::EnrollInvite(e) = entry.body() {
            check_invite_cut(cut, e.invite_expires_at)?;
        } else {
            let latest = store::cut_id(conn, cut.group, None).await? == Some(*id);
            check_account_cut(cut, cut.group, latest, now)?;
        }
    }
    match entry.body() {
        Body::EnrollInviteRoot(e) => {
            free_or_same(conn, Slot::EnrollCode(&e.code), entry.id()).await?;
            free_or_same(conn, Slot::Commitment(&e.commitment), entry.id()).await
        }
        Body::EnrollInvite(e) => {
            free_or_same(conn, Slot::EnrollCode(&e.code), entry.id()).await?;
            free_or_same(conn, Slot::Commitment(&e.commitment), entry.id()).await
        }
        Body::Account(a) => check_account(conn, a, now).await,
        Body::Rotate(r) => {
            let lineage = lineage(conn, &r.account, now).await?;
            if !any_last(conn, &lineage).await? {
                // La llave no tiene cuenta.
                return Err(RuleCode::RotationRejected.into());
            }
            if store::has_other_rotation(conn, &r.account, entry.id()).await? {
                return Err(RuleCode::RotationRejected.into());
            }
            for pending in store::claims(conn, Slot::Rotating(&r.account)).await? {
                if pending != entry.id()
                    && !store::is_cancelled(conn, &store::id32(&pending)?).await?
                {
                    return Err(RuleCode::RotationRejected.into());
                }
            }
            free_or_same(conn, Slot::KeyUsed(&r.new_account), entry.id())
                .await
                .map_err(|e| match e {
                    RegistryError::Rule(_) => RuleCode::RotationRejected.into(),
                    other => other,
                })
        }
        Body::RotateCancel(c) => {
            let rotate = store::rotation(conn, sets, &c.rotate)
                .await?
                .ok_or(RuleCode::ListIncomplete)?;
            Ok(check_cancel(&c.rotate, &rotate, c)?)
        }
        Body::Cut(c) => {
            // Uno por grupo y número, y siempre detrás del último.
            if store::cut_id(conn, c.group, None).await? != c.prev {
                return Err(
                    core_error(ErrorCode::CutContinuity, "no sigue al último corte").into(),
                );
            }
            free_or_same(conn, Slot::Cut(c.group, c.number), entry.id()).await
        }
        Body::WitnessSet(_) => Ok(()),
        _ => Err(RuleCode::ClassNotAccepted.into()),
    }
}

async fn free_or_same(
    conn: &mut PgConnection,
    slot: Slot<'_>,
    id: &Id,
) -> Result<(), RegistryError> {
    match store::claim(conn, slot).await? {
        Some(owner) if owner != id => Err(RuleCode::CodeUsed.into()),
        _ => Ok(()),
    }
}

/// La llave y las que sustituye en `now`. Falla si la llave ya se retiró, o si es la nueva
/// de un cambio que todavía no surte efecto.
async fn lineage(
    conn: &mut PgConnection,
    account: &Id,
    now: i64,
) -> Result<Vec<Id>, RegistryError> {
    let rotations: Vec<RotationRecord> = store::rotations_of(conn, account)
        .await?
        .into_iter()
        .map(|(_, r)| r)
        .collect();
    let retired = |r: &RotationRecord| r.account == *account && r.effective_at <= now;
    let waiting = |r: &RotationRecord| r.new_account == *account && r.effective_at > now;
    if rotations.iter().any(|r| retired(r) || waiting(r)) {
        return Err(RuleCode::KeyInactive.into());
    }
    let mut keys = vec![*account];
    let mut next = 0;
    while let Some(key) = keys.get(next).copied() {
        next += 1;
        for r in &rotations {
            if r.new_account == key && r.effective_at <= now && !keys.contains(&r.account) {
                keys.push(r.account);
            }
        }
    }
    Ok(keys)
}

async fn any_last(conn: &mut PgConnection, keys: &[Id]) -> Result<bool, RegistryError> {
    for key in keys {
        if store::last_valid_from(conn, key).await?.is_some() {
            return Ok(true);
        }
    }
    Ok(false)
}

async fn check_account(
    conn: &mut PgConnection,
    a: &Account,
    now: i64,
) -> Result<(), RegistryError> {
    let lineage = lineage(conn, &a.account, now).await?;
    // Una llave nueva cuyo cambio se canceló queda gastada: no abre otra cuenta.
    if lineage.len() == 1
        && store::last_valid_from(conn, &a.account).await?.is_none()
        && store::claim(conn, Slot::KeyUsed(&a.account))
            .await?
            .is_some()
    {
        return Err(RuleCode::KeyInactive.into());
    }
    if let Some(owner) = store::claim(conn, Slot::AccountCode(&a.code)).await?
        && !lineage.iter().any(|k| owner == k)
    {
        return Err(RuleCode::CodeUsed.into());
    }
    let mut has_previous_epoch = false;
    for key in &lineage {
        if let Some(code) = store::claim(conn, Slot::AccountEpoch(key, a.epoch)).await?
            && code != a.code
        {
            return Err(RuleCode::CodeUsed.into());
        }
        if store::last_valid_from(conn, key)
            .await?
            .is_some_and(|last| a.valid_from <= last)
        {
            return Err(RuleCode::RenewalOrder.into());
        }
        has_previous_epoch |= store::claim(conn, Slot::AccountEpoch(key, a.epoch - 1))
            .await?
            .is_some();
    }
    // Un código de la época siguiente, antes de que empiece, solo para quien ya usó el de
    // la actual: así nadie tiene dos cuentas en el cambio de época.
    if a.valid_from < a.epoch.saturating_mul(EPOCH) && !has_previous_epoch {
        return Err(RuleCode::EpochOrder.into());
    }
    Ok(())
}
