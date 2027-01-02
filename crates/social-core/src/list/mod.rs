//! Lista pública de verificación (`docs/06` §11, ADR-030 y ADR-033): forma de cada
//! entrada, identificador, firmas de las partes, confirmación de los testigos y reglas
//! que no dependen del almacén.
//!
//! Lo que **no** hace este módulo:
//! - Comprobar la prueba de pertenencia ni la raíz de un corte. Las comprueba
//!   `services/registry` con el sistema de pruebas de ADR-041. [`Entry::proof_statement`] dice qué debe
//!   demostrar la prueba; hasta comprobarla, una entrada sin confirmar no vale nada.
//! - Guardar estado. Las reglas que necesitan la lista entera (un código, una llave; una
//!   rotación pendiente por llave) las aplica el servicio de F1-T28.

mod entry;
mod fields;
mod rules;

pub use entry::{
    Account, Body, Confirmation, Cut, EnrollInvite, EnrollInviteRoot, Entry, LIST_VERSION,
    ListContext, MAX_CUT_BYTES, MAX_ENTRY_BYTES, MAX_WITNESSES, ProofStatement, Rotate,
    RotateCancel, WitnessSet, check_entry, confirmed_digest, invite_grant_digest, invite_root_code,
    witness_message,
};
#[cfg(feature = "membership")]
pub(crate) use entry::{account_scope, entry_id, invite_scope};
pub use fields::{CLASSES, ClassSpec, ListField, ListFieldType};
pub use rules::{
    AccountRecord, RotationRecord, check_account_cut, check_cancel, check_cut_successor,
    check_invite_cut, check_reception, check_witness_set_replacement, deciding_entry, level_at,
};

use crate::kinds::DAY;

/// Separación entre las horas fijas de la lista: 6 horas.
pub const MARK: i64 = 6 * 3_600;
/// Duración de una época de cuenta: 180 días (`docs/05` §8).
pub const EPOCH: i64 = 180 * DAY;
/// Días finales de una época en los que ya se puede usar el código de la siguiente.
pub const EPOCH_OVERLAP: i64 = 30 * DAY;
/// Vigencia de una entrada de cuenta: 100 días.
pub const ACCOUNT_VALIDITY: i64 = 100 * DAY;
/// Tiempo que dura el nivel 2 o 3 de una entrada de cuenta: 10 días.
pub const LEVEL_VALIDITY: i64 = 10 * DAY;
/// Nivel 2 de prueba de una invitación: 60 días (ADR-029).
pub const INVITE_TRIAL: i64 = 60 * DAY;
/// Periodo de las casillas de invitación: 30 días.
pub const INVITE_PERIOD: i64 = 30 * DAY;
/// Vida de una invitación sin usar: 7 días.
pub const INVITE_VALIDITY: i64 = 7 * DAY;
/// Casillas de invitación por identidad y periodo.
pub const INVITE_SLOTS: i64 = 10;
/// Compromisos que debe tener un corte para que una cuenta o una invitación lo use.
pub const MIN_CUT_SIZE: usize = 20;
/// Antigüedad máxima de un corte que ya no es el último: 24 horas.
pub const CUT_MAX_AGE: i64 = DAY;
/// Un testigo repite el corte pasado este tiempo, aunque no haya cambios (ADR-043). La app los
/// admite hasta las 24 horas: queda margen si se para un rato.
pub const CUT_REFRESH: i64 = 2 * MARK;
/// Con este número de testigos en un conjunto, la llave de emergencia no puede nombrar
/// ninguno de los siguientes (ADR-034).
pub const EMERGENCY_RETIRED_AT: usize = 4;
/// Sistema de pruebas 1: `semaphore-rs` con ProveKit (ADR-030, punto 1).
pub const PROOF_SYSTEM_1: i64 = 1;

/// Grupo de compromisos al que corresponde un corte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    /// Quien tiene al menos nivel 1.
    Level1,
    /// Quien tiene al menos nivel 2.
    Level2,
    /// Quien tiene nivel 3.
    Level3,
    /// Quien puede invitar durante la alfa (ADR-030, punto 5).
    Inviters,
}

impl Group {
    /// Nombres en el protocolo, en el orden de la enumeración.
    pub const NAMES: [&'static str; 4] = ["level1", "level2", "level3", "inviters"];

    /// Nombre en el protocolo.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Level1 => Self::NAMES[0],
            Self::Level2 => Self::NAMES[1],
            Self::Level3 => Self::NAMES[2],
            Self::Inviters => Self::NAMES[3],
        }
    }

    /// Interpreta el nombre del protocolo.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        [Self::Level1, Self::Level2, Self::Level3, Self::Inviters]
            .into_iter()
            .find(|g| g.as_str() == name)
    }

    /// Grupo con el que se demuestra un nivel.
    #[must_use]
    pub const fn for_level(level: u8) -> Option<Self> {
        match level {
            1 => Some(Self::Level1),
            2 => Some(Self::Level2),
            3 => Some(Self::Level3),
            _ => None,
        }
    }
}

/// Última hora fija que no es posterior a `t`.
#[must_use]
pub const fn last_mark(t: i64) -> i64 {
    t.div_euclid(MARK).saturating_mul(MARK)
}

/// Primera hora fija estrictamente posterior a `t`.
#[must_use]
pub const fn next_mark(t: i64) -> i64 {
    (t.div_euclid(MARK) + 1).saturating_mul(MARK)
}
