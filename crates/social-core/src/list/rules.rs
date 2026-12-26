//! Reglas puras entre entradas: llegada, continuidad de los cortes, corte que puede usar
//! una cuenta y nivel de una cuenta en un instante.

use super::entry::{Account, Body, Cut, Entry};
use super::{CUT_MAX_AGE, Group, MARK, MIN_CUT_SIZE, next_mark};
use crate::kinds::ROTATE_DELAY;
use crate::{CoreError, ErrorCode};

/// Margen entre el reloj del testigo y el `created_at` de un cambio de llave: 10 minutos.
const CLOCK_SKEW: i64 = 600;

fn window(msg: &str) -> CoreError {
    CoreError::new(ErrorCode::EntryWindow, msg)
}

fn check_mark(valid_from: i64, now: i64) -> Result<(), CoreError> {
    let first = next_mark(now);
    if valid_from != first && valid_from != first.saturating_add(MARK) {
        return Err(window(
            "valid_from: debe ser la primera o la segunda hora fija después de llegar",
        ));
    }
    Ok(())
}

/// Lo que comprueba un testigo con su reloj (`now`) antes de firmar una entrada nueva.
/// No se aplica a entradas ya confirmadas.
///
/// # Errors
/// `E_ENTRY_WINDOW` si la entrada llega fuera de plazo.
pub fn check_reception(entry: &Entry, now: i64) -> Result<(), CoreError> {
    let not_expired = |expires_at: i64| {
        if now >= expires_at {
            return Err(window("la invitación venció"));
        }
        Ok(())
    };
    match entry.body() {
        Body::EnrollInviteRoot(e) => {
            not_expired(e.invite_expires_at)?;
            check_mark(e.valid_from, now)
        }
        Body::EnrollInvite(e) => {
            not_expired(e.invite_expires_at)?;
            check_mark(e.valid_from, now)
        }
        Body::Account(a) => check_mark(a.valid_from, now),
        Body::Cut(c) => {
            if c.as_of != next_mark(now).saturating_sub(MARK) {
                return Err(window("as_of: debe ser la última hora fija"));
            }
            Ok(())
        }
        Body::Rotate(r) => {
            if (r.created_at.saturating_sub(now)).abs() > CLOCK_SKEW {
                return Err(window("event: created_at lejos del reloj del testigo"));
            }
            // Desde la llegada, no desde `created_at`: quien robe la llave no puede
            // acortar el plazo que tiene el dueño para cancelar.
            if r.effective_at < now.saturating_add(ROTATE_DELAY) {
                return Err(window("event: faltan las 72 horas desde la llegada"));
            }
            if r.effective_at > now.saturating_add(ROTATE_DELAY + CUT_MAX_AGE) {
                return Err(window("event: effective_at demasiado lejos"));
            }
            Ok(())
        }
        Body::RotateCancel(_) | Body::WitnessSet(_) => Ok(()),
    }
}

/// Comprueba que `next` sigue a `prev` (con identificador `prev_id`): mismo grupo, número
/// siguiente, hora posterior, y ningún compromiso perdido salvo por vencimiento.
/// `is_current(c)` dice si `c` tiene una inscripción confirmada que da ese grupo en
/// `next.as_of`.
///
/// # Errors
/// `E_CUT_CONTINUITY` si no se cumple.
pub fn check_cut_successor(
    prev_id: &[u8; 32],
    prev: &Cut,
    next: &Cut,
    is_current: &dyn Fn(&[u8; 32]) -> bool,
) -> Result<(), CoreError> {
    let err = |msg: &str| Err(CoreError::new(ErrorCode::CutContinuity, msg));
    if next.group != prev.group
        || next.number != prev.number.saturating_add(1)
        || next.prev != Some(*prev_id)
        || next.as_of <= prev.as_of
    {
        return err("no sigue al corte anterior");
    }
    if next.commitments.iter().any(|c| !is_current(c)) {
        return err("incluye un compromiso sin inscripción vigente");
    }
    // Las listas van ordenadas (lo comprueba `check_entry`).
    if prev
        .commitments
        .iter()
        .any(|c| is_current(c) && next.commitments.binary_search(c).is_err())
    {
        return err("falta un compromiso vigente del corte anterior");
    }
    Ok(())
}

/// Comprueba que el corte sirve ahora para demostrar pertenencia a `group`: grupo
/// correcto, al menos 20 compromisos, y es el último o tiene menos de 24 horas.
///
/// # Errors
/// `E_CUT_GROUP`, `E_CUT_TOO_SMALL` o `E_CUT_STALE`.
pub fn check_account_cut(
    cut: &Cut,
    group: Group,
    is_latest: bool,
    now: i64,
) -> Result<(), CoreError> {
    if cut.group != group {
        return Err(CoreError::new(
            ErrorCode::CutGroup,
            format!("se esperaba el grupo {}", group.as_str()),
        ));
    }
    if cut.commitments.len() < MIN_CUT_SIZE {
        return Err(CoreError::new(
            ErrorCode::CutTooSmall,
            format!("hacen falta {MIN_CUT_SIZE} compromisos"),
        ));
    }
    if !is_latest && cut.as_of < now.saturating_sub(CUT_MAX_AGE) {
        return Err(CoreError::new(
            ErrorCode::CutStale,
            "hay un corte más reciente",
        ));
    }
    Ok(())
}

/// Entrada `account` confirmada, reducida a lo que decide el nivel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccountRecord {
    /// Llave de la cuenta.
    pub account: [u8; 32],
    /// Nivel demostrado.
    pub level: u8,
    /// Vale desde este instante (incluido).
    pub valid_from: i64,
    /// Fin del nivel 2 o 3 (excluido).
    pub level_until: Option<i64>,
    /// Fin de la entrada (excluido).
    pub valid_until: i64,
}

impl From<&Account> for AccountRecord {
    fn from(a: &Account) -> Self {
        Self {
            account: a.account,
            level: a.level,
            valid_from: a.valid_from,
            level_until: a.level_until,
            valid_until: a.valid_until,
        }
    }
}

/// Cambio de llave confirmado y no cancelado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RotationRecord {
    /// Llave que se retira.
    pub account: [u8; 32],
    /// Llave nueva.
    pub new_account: [u8; 32],
    /// Instante en que surte efecto (incluido).
    pub effective_at: i64,
}

/// Nivel de `account` en el instante `at`, con las entradas y rotaciones confirmadas que
/// se conocen. `None` si no tiene entrada vigente o si su llave ya se retiró.
///
/// Cuenta la entrada vigente de `valid_from` mayor y, si empatan, la de nivel más bajo
/// (ADR-027). Una llave nueva hereda las entradas de la que sustituye.
#[must_use]
pub fn level_at(
    account: &[u8; 32],
    at: i64,
    entries: &[AccountRecord],
    rotations: &[RotationRecord],
) -> Option<u8> {
    let effective = |r: &&RotationRecord| r.effective_at <= at;
    if rotations
        .iter()
        .filter(effective)
        .any(|r| r.account == *account)
    {
        return None;
    }
    // La cadena de llaves anteriores. El tope evita un ciclo si los datos son hostiles.
    let mut keys = vec![*account];
    while let Some(r) = rotations
        .iter()
        .filter(effective)
        .find(|r| keys.last() == Some(&r.new_account) && !keys.contains(&r.account))
    {
        keys.push(r.account);
    }
    entries
        .iter()
        .filter(|e| keys.contains(&e.account) && e.valid_from <= at && at < e.valid_until)
        .map(|e| {
            let level = match e.level_until {
                Some(until) if at < until => e.level,
                _ => 1,
            };
            (e.valid_from, std::cmp::Reverse(level))
        })
        .max()
        .map(|(_, std::cmp::Reverse(level))| level)
}
