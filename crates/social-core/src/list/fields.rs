//! Tabla de campos de cada clase de entrada. La usan la validación y los esquemas JSON
//! (`crate::schema`), para que no puedan divergir.

use std::collections::BTreeMap;

use social_crypto::VerifyingKey;

use super::{Group, INVITE_SLOTS, MARK, PROOF_SYSTEM_1};
use crate::hexfmt::decode_fixed;
use crate::{CoreError, ErrorCode, Json};

/// Formato de un campo del cuerpo de una entrada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListFieldType {
    /// 32 bytes en hexadecimal.
    Hex32,
    /// Llave pública Ed25519 válida.
    Key,
    /// Elemento distinto de cero del campo del sistema de pruebas, en su única escritura
    /// (ADR-033).
    Element,
    /// Entero no negativo.
    NonNegInt,
    /// Entero entre dos límites, incluidos.
    Range(i64, i64),
    /// Hora fija: múltiplo de 6 horas.
    Mark,
    /// Nombre de un grupo.
    Group,
    /// Lista ordenada y sin repetir de elementos del campo.
    ElementList,
    /// Lista ordenada y sin repetir de 1 a `n` llaves públicas.
    KeyList(usize),
    /// Evento `account.rotate` completo.
    RotateEvent,
}

/// Campo del cuerpo de una entrada.
#[derive(Debug, Clone, Copy)]
pub struct ListField {
    /// Nombre.
    pub name: &'static str,
    /// Formato.
    pub ty: ListFieldType,
    /// Obligatorio.
    pub required: bool,
}

/// Clase de entrada.
#[derive(Debug, Clone, Copy)]
pub struct ClassSpec {
    /// Nombre en el protocolo.
    pub class: &'static str,
    /// Campos del cuerpo, en el orden en que se comprueban.
    pub fields: &'static [ListField],
    /// Quién firma cada elemento de `sigs`, en orden.
    pub signers: &'static [&'static str],
    /// La entrada lleva una prueba.
    pub proof: bool,
    /// La confirman los testigos. Si no, vale con sus propias firmas.
    pub witnessed: bool,
    /// Reglas entre campos que JSON Schema no expresa.
    pub rules: &'static str,
}

const fn req(name: &'static str, ty: ListFieldType) -> ListField {
    ListField {
        name,
        ty,
        required: true,
    }
}

const fn opt(name: &'static str, ty: ListFieldType) -> ListField {
    ListField {
        name,
        ty,
        required: false,
    }
}

use ListFieldType as F;

const SYSTEM: ListField = req("proof_system", F::Range(PROOF_SYSTEM_1, PROOF_SYSTEM_1));

const WITNESS_SET_FIELDS: &[ListField] = &[
    req("number", F::Range(2, crate::json::MAX_SAFE_INT)),
    req("witnesses", F::KeyList(super::MAX_WITNESSES)),
    req("confirmed_count", F::NonNegInt),
    req("confirmed_digest", F::Hex32),
];

/// Clases de entrada (`docs/06` §11). Añadir una exige ADR.
pub const CLASSES: &[ClassSpec] = &[
    ClassSpec {
        class: "enroll.invite_root",
        fields: &[
            req("invite_key", F::Key),
            req("invite_expires_at", F::NonNegInt),
            req("code", F::Hex32),
            req("commitment", F::Element),
            req("valid_from", F::Mark),
        ],
        signers: &[
            "invite_key sobre id",
            "llave de arranque sobre el permiso de la invitación",
        ],
        proof: false,
        witnessed: true,
        rules: "code = SHA-256 del permiso; valid_from <= invite_expires_at + 12 h.",
    },
    ClassSpec {
        class: "enroll.invite",
        fields: &[
            SYSTEM,
            req("invite_key", F::Key),
            req("invite_expires_at", F::NonNegInt),
            req("period", F::NonNegInt),
            req("slot", F::Range(0, INVITE_SLOTS - 1)),
            req("cut", F::Hex32),
            req("code", F::Element),
            req("commitment", F::Element),
            req("valid_from", F::Mark),
        ],
        signers: &["invite_key sobre id"],
        proof: true,
        witnessed: true,
        rules: "invite_expires_at entre el inicio del periodo y 7 días después de su fin; valid_from posterior al inicio del periodo y <= invite_expires_at + 12 h.",
    },
    ClassSpec {
        class: "cut",
        fields: &[
            req("group", F::Group),
            req("number", F::Range(1, crate::json::MAX_SAFE_INT)),
            req("as_of", F::Mark),
            opt("prev", F::Hex32),
            req("root", F::Element),
            req("commitments", F::ElementList),
        ],
        signers: &[],
        proof: false,
        witnessed: true,
        rules: "prev falta solo si number es 1; root es la raíz del árbol de commitments en su orden.",
    },
    ClassSpec {
        class: "account",
        fields: &[
            SYSTEM,
            req("account", F::Key),
            req("level", F::Range(1, 3)),
            req("epoch", F::NonNegInt),
            req("valid_from", F::Mark),
            opt("level_until", F::NonNegInt),
            req("valid_until", F::NonNegInt),
            req("cut", F::Hex32),
            req("code", F::Element),
        ],
        signers: &["account sobre id"],
        proof: true,
        witnessed: true,
        rules: "valid_from entre 30 días antes del inicio de la época y su fin; valid_until = min(valid_from + 100 días, fin de la época); level_until = min(valid_from + 10 días, valid_until), solo en los niveles 2 y 3.",
    },
    ClassSpec {
        class: "rotate",
        fields: &[req("event", F::RotateEvent)],
        signers: &["new_account sobre id"],
        proof: false,
        witnessed: true,
        rules: "event es un account.rotate válido firmado por la raíz de su cuenta; new_account distinta de account; effective_at es una hora fija.",
    },
    ClassSpec {
        class: "rotate.cancel",
        fields: &[
            req("account", F::Key),
            req("rotate", F::Hex32),
            req("at", F::Mark),
        ],
        signers: &["account sobre id"],
        proof: false,
        witnessed: true,
        rules: "rotate es el id de una entrada rotate de la misma cuenta; at es anterior a su effective_at.",
    },
    ClassSpec {
        class: "witness_set",
        fields: WITNESS_SET_FIELDS,
        signers: &[],
        proof: false,
        witnessed: true,
        rules: "La confirma el conjunto number - 1.",
    },
    ClassSpec {
        class: "witness_set.emergency",
        fields: WITNESS_SET_FIELDS,
        signers: &["llave de emergencia sobre id"],
        proof: false,
        witnessed: false,
        rules: "No lleva confirmation. Ningún conjunto anterior a number tuvo 4 testigos o más.",
    },
];

/// Orden del campo escalar de BN254, en big-endian: todo elemento es menor.
const FIELD_ORDER: [u8; 32] = [
    0x30, 0x64, 0x4e, 0x72, 0xe1, 0x31, 0xa0, 0x29, 0xb8, 0x50, 0x45, 0xb6, 0x81, 0x81, 0x58, 0x5d,
    0x28, 0x33, 0xe8, 0x48, 0x79, 0xb9, 0x70, 0x91, 0x43, 0xe1, 0xf5, 0x93, 0xf0, 0x00, 0x00, 0x01,
];

pub(super) fn schema_err(field: &str, msg: &str) -> CoreError {
    CoreError::new(ErrorCode::Schema, format!("{field}: {msg}"))
}

fn element(s: &str, field: &str) -> Result<[u8; 32], CoreError> {
    let bytes = decode_fixed::<32>(s, field)?;
    // El cero marca una hoja vacía del árbol: no puede ser un compromiso.
    if bytes == [0; 32] || bytes >= FIELD_ORDER {
        return Err(schema_err(field, "fuera del campo del sistema de pruebas"));
    }
    Ok(bytes)
}

fn key(s: &str, field: &str) -> Result<[u8; 32], CoreError> {
    let bytes = decode_fixed::<32>(s, field)?;
    VerifyingKey::from_bytes(&bytes)
        .map_err(|_| CoreError::new(ErrorCode::PublicKeyInvalid, field))?;
    Ok(bytes)
}

fn text<'a>(value: &'a Json, field: &str) -> Result<&'a str, CoreError> {
    value
        .as_str()
        .ok_or_else(|| schema_err(field, "debe ser una cadena"))
}

fn sorted_list(
    value: &Json,
    field: &str,
    parse: fn(&str, &str) -> Result<[u8; 32], CoreError>,
) -> Result<Vec<[u8; 32]>, CoreError> {
    let items = value
        .as_array()
        .ok_or_else(|| schema_err(field, "debe ser una lista"))?
        .iter()
        .map(|v| parse(text(v, field)?, field))
        .collect::<Result<Vec<_>, _>>()?;
    if items.windows(2).any(|w| w[0] >= w[1]) {
        return Err(schema_err(field, "debe ir en orden y sin repetir"));
    }
    Ok(items)
}

/// Cuerpo ya comprobado contra la tabla. Los captadores no fallan para campos declarados.
pub(super) struct Fields<'a>(&'a BTreeMap<String, Json>);

impl<'a> Fields<'a> {
    /// Comprueba cada campo en el orden de la tabla y después los campos desconocidos.
    pub(super) fn check(
        spec: &ClassSpec,
        body: &'a BTreeMap<String, Json>,
    ) -> Result<Self, CoreError> {
        for f in spec.fields {
            match body.get(f.name) {
                Some(value) => check_field(f, value)?,
                None if f.required => return Err(schema_err(f.name, "falta")),
                None => {}
            }
        }
        if let Some(extra) = body
            .keys()
            .find(|k| !spec.fields.iter().any(|f| f.name == k.as_str()))
        {
            return Err(CoreError::new(ErrorCode::UnknownField, extra.clone()));
        }
        Ok(Self(body))
    }

    pub(super) fn get(&self, name: &str) -> Result<&'a Json, CoreError> {
        self.0.get(name).ok_or_else(|| schema_err(name, "falta"))
    }

    pub(super) fn int(&self, name: &str) -> Result<i64, CoreError> {
        self.get(name)?
            .as_int()
            .ok_or_else(|| schema_err(name, "debe ser un entero"))
    }

    pub(super) fn opt_int(&self, name: &str) -> Result<Option<i64>, CoreError> {
        self.0.get(name).map(|_| self.int(name)).transpose()
    }

    pub(super) fn bytes(&self, name: &str) -> Result<[u8; 32], CoreError> {
        decode_fixed(text(self.get(name)?, name)?, name)
    }

    pub(super) fn opt_bytes(&self, name: &str) -> Result<Option<[u8; 32]>, CoreError> {
        self.0.get(name).map(|_| self.bytes(name)).transpose()
    }

    pub(super) fn group(&self, name: &str) -> Result<Group, CoreError> {
        Group::parse(text(self.get(name)?, name)?)
            .ok_or_else(|| schema_err(name, "grupo desconocido"))
    }

    pub(super) fn list(&self, name: &str) -> Result<Vec<[u8; 32]>, CoreError> {
        sorted_list(self.get(name)?, name, decode_fixed::<32>)
    }
}

fn check_field(f: &ListField, value: &Json) -> Result<(), CoreError> {
    let int = || {
        value
            .as_int()
            .ok_or_else(|| schema_err(f.name, "debe ser un entero"))
    };
    match f.ty {
        F::Hex32 => decode_fixed::<32>(text(value, f.name)?, f.name).map(drop),
        F::Key => key(text(value, f.name)?, f.name).map(drop),
        F::Element => element(text(value, f.name)?, f.name).map(drop),
        F::NonNegInt if int()? < 0 => Err(schema_err(f.name, "no puede ser negativo")),
        F::NonNegInt => Ok(()),
        F::Range(min, max) if !(min..=max).contains(&int()?) => {
            Err(schema_err(f.name, "fuera de los valores admitidos"))
        }
        F::Range(..) => Ok(()),
        F::Mark if int()? < 0 || int()? % MARK != 0 => {
            Err(schema_err(f.name, "debe ser una hora fija (cada 6 horas)"))
        }
        F::Mark => Ok(()),
        F::Group => Group::parse(text(value, f.name)?)
            .map(drop)
            .ok_or_else(|| schema_err(f.name, "grupo desconocido")),
        F::ElementList => sorted_list(value, f.name, element).map(drop),
        F::KeyList(max) => {
            let n = sorted_list(value, f.name, key)?.len();
            if n == 0 || n > max {
                return Err(schema_err(f.name, "número de llaves no admitido"));
            }
            Ok(())
        }
        F::RotateEvent => value
            .as_object()
            .map(drop)
            .ok_or_else(|| schema_err(f.name, "debe ser un evento")),
    }
}
