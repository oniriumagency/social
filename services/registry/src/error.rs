//! Errores con código estable.

use std::fmt;

use social_core::{CoreError, ErrorCode};

/// Regla que necesita la lista entera, con su código estable (`docs/06` §11.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleCode {
    /// Este nodo no tiene sistema de pruebas y no acepta entradas.
    ProofUnavailable,
    /// Falta la prueba de una entrada que la necesita.
    ProofMissing,
    /// La prueba o la raíz de un corte no son válidas.
    ProofInvalid,
    /// Falta algo que la entrada cita. Vale volver a intentarlo cuando llegue.
    ListIncomplete,
    /// El código, la invitación o el compromiso ya se usó.
    CodeUsed,
    /// La llave ya se retiró, o todavía no surte efecto.
    KeyInactive,
    /// El cambio de llave no se admite.
    RotationRejected,
    /// La renovación no es posterior a la entrada anterior.
    RenewalOrder,
    /// Un código de la época siguiente sin el de la actual.
    EpochOrder,
    /// Este nodo no es testigo del conjunto vigente.
    NotWitness,
    /// La clase no la puede pedir alguien de fuera.
    ClassNotAccepted,
    /// La confirmó un conjunto de testigos que ya no vale.
    WitnessSetRetired,
    /// Los identificadores dados no son los que fija el cambio de testigos.
    DigestMismatch,
}

impl RuleCode {
    /// Código textual estable.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ProofUnavailable => "E_PROOF_UNAVAILABLE",
            Self::ProofMissing => "E_PROOF_MISSING",
            Self::ProofInvalid => "E_PROOF_INVALID",
            Self::ListIncomplete => "E_LIST_INCOMPLETE",
            Self::CodeUsed => "E_CODE_USED",
            Self::KeyInactive => "E_KEY_INACTIVE",
            Self::RotationRejected => "E_ROTATION_REJECTED",
            Self::RenewalOrder => "E_RENEWAL_ORDER",
            Self::EpochOrder => "E_EPOCH_ORDER",
            Self::NotWitness => "E_NOT_WITNESS",
            Self::ClassNotAccepted => "E_CLASS_NOT_ACCEPTED",
            Self::WitnessSetRetired => "E_WITNESS_SET_RETIRED",
            Self::DigestMismatch => "E_DIGEST_MISMATCH",
        }
    }
}

/// Error de la lista. Ningún mensaje lleva códigos, compromisos ni llaves.
#[derive(Debug)]
pub enum RegistryError {
    /// La entrada no cumple una regla del núcleo.
    Core(CoreError),
    /// La entrada no cumple una regla que necesita la lista entera.
    Rule(RuleCode),
    /// Falló la base de datos.
    Db(sqlx::Error),
    /// La base de datos contiene algo que este programa no escribió así.
    Corrupt(&'static str),
}

impl RegistryError {
    /// Código textual estable.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Core(e) => e.code.as_str(),
            Self::Rule(code) => code.as_str(),
            Self::Db(_) => "E_DB",
            Self::Corrupt(_) => "E_DB_CORRUPT",
        }
    }
}

impl RegistryError {
    /// Puede faltar algo que llegue después: vale volver a intentarlo con la misma entrada.
    #[must_use]
    pub fn may_resolve(&self) -> bool {
        match self {
            Self::Rule(code) => *code == RuleCode::ListIncomplete,
            Self::Core(e) => e.code == ErrorCode::CutContinuity,
            Self::Db(_) | Self::Corrupt(_) => false,
        }
    }
}

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Core(e) => write!(f, "{}: {}", self.code(), e.detail),
            // El mensaje de sqlx puede llevar valores: solo sale el código.
            Self::Rule(_) | Self::Db(_) => f.write_str(self.code()),
            Self::Corrupt(what) => write!(f, "{}: {what}", self.code()),
        }
    }
}

impl std::error::Error for RegistryError {}

impl From<CoreError> for RegistryError {
    fn from(e: CoreError) -> Self {
        Self::Core(e)
    }
}

impl From<RuleCode> for RegistryError {
    fn from(code: RuleCode) -> Self {
        Self::Rule(code)
    }
}

impl From<sqlx::Error> for RegistryError {
    fn from(e: sqlx::Error) -> Self {
        Self::Db(e)
    }
}

/// Error del núcleo que detecta este crate con la lista entera delante.
pub fn core_error(code: ErrorCode, detail: &str) -> CoreError {
    CoreError {
        code,
        detail: detail.to_owned(),
    }
}
