//! Lo que se dicen dos administradores a través de sus porteros (`docs/08` §3.2). Un byte
//! de tipo y los campos. Todo lo que llega es dato hostil.

use social_core::Json;
use social_crypto::{Signature, SigningKey, VerifyingKey, sha256};
use social_link::{MAX_BODY_BYTES, TransportKey};

use crate::Summary;

/// Vigencia de la autorización de una llave de transporte.
pub const PASS_VALIDITY: i64 = 24 * 3_600;
/// Diferencia admitida entre los relojes de dos nodos.
const CLOCK_SKEW: i64 = 600;
/// Bytes de una entrada en cada mensaje al ponerse al día.
pub const PART_BYTES: usize = MAX_BODY_BYTES - 5;
/// Identificadores en cada mensaje.
pub const IDS_PER_PAGE: u16 = 32_000;
const PASS_DOMAIN: &str = "social/node/v1";

/// Entrada más grande que cabe en un mensaje.
pub const MAX_ENTRY_IN_MESSAGE: usize = MAX_BODY_BYTES - 1;
/// Entrada sin confirmar más grande que se admite: deja sitio a las firmas de 64 testigos
/// (unos 13 KiB), que se le añaden al confirmarla.
pub const MAX_NEW_ENTRY: usize = MAX_ENTRY_IN_MESSAGE - 16 * 1_024;

/// Autorización que firma la llave del nodo para la llave de transporte de su portero
/// (ADR-031, punto 3). La llave de transporte no viaja: es la de la propia conexión.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pass {
    /// Llave pública del nodo.
    pub node: [u8; 32],
    /// Hasta cuándo vale, en segundos Unix.
    pub expires_at: i64,
    signature: [u8; 64],
}

fn pass_message(transport: &TransportKey, expires_at: i64) -> [u8; 32] {
    sha256(
        &Json::Array(vec![
            PASS_DOMAIN.into(),
            hex::encode(transport).into(),
            Json::Int(expires_at),
        ])
        .to_canonical_vec(),
    )
}

impl Pass {
    /// Autoriza `transport` desde `now`.
    pub fn new(key: &SigningKey, transport: &TransportKey, now: i64) -> Self {
        let expires_at = now.saturating_add(PASS_VALIDITY);
        Self {
            node: key.verifying_key().to_bytes(),
            expires_at,
            signature: key.sign(&pass_message(transport, expires_at)).to_bytes(),
        }
    }

    /// La llave del nodo autorizó `transport`, la llave de esta conexión, y sigue vigente.
    pub fn is_valid(&self, transport: &TransportKey, now: i64) -> bool {
        let latest = now.saturating_add(PASS_VALIDITY + CLOCK_SKEW);
        (now..=latest).contains(&self.expires_at)
            && verify(
                &self.node,
                &pass_message(transport, self.expires_at),
                &self.signature,
            )
    }

    fn encode(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.node);
        out.extend_from_slice(&self.expires_at.to_be_bytes());
        out.extend_from_slice(&self.signature);
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let (node, rest) = bytes.split_first_chunk()?;
        let (expires_at, rest) = rest.split_first_chunk()?;
        Some(Self {
            node: *node,
            expires_at: i64::from_be_bytes(*expires_at),
            signature: rest.try_into().ok()?,
        })
    }
}

/// `signature` es de `key` sobre `message`.
pub fn verify(key: &[u8; 32], message: &[u8], signature: &[u8; 64]) -> bool {
    match (
        VerifyingKey::from_bytes(key),
        Signature::from_slice(signature),
    ) {
        (Ok(key), Ok(signature)) => key.verify_strict(message, &signature).is_ok(),
        _ => false,
    }
}

/// Lo que un nodo pide a otro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// Quién soy. Es lo primero de toda conexión; la respuesta es otro `Hello`.
    Hello(Pass),
    /// Firma esta entrada como testigo.
    Sign(Vec<u8>),
    /// Guarda esta entrada, que ya está confirmada.
    Confirmed(Vec<u8>),
    /// Resumen de tu lista.
    Summary,
    /// El cambio de testigos con este número.
    WitnessSet(i64),
    /// Identificadores confirmados por conjuntos anteriores a `below`, después de `after`.
    Ids {
        /// Primer conjunto que no interesa.
        below: i64,
        /// Último identificador que ya se conoce.
        after: [u8; 32],
    },
    /// Una entrada confirmada, desde el byte `offset`.
    Entry {
        /// Identificador.
        id: [u8; 32],
        /// Primer byte que falta.
        offset: u32,
    },
}

/// Lo que contesta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// Quién soy yo.
    Hello(Pass),
    /// La entrada quedó guardada, o ya lo estaba.
    Done,
    /// Mi firma de testigo.
    Signed {
        /// Conjunto con el que firma.
        set: i64,
        /// Firma de `witness_message(set, id)`.
        signature: [u8; 64],
    },
    /// La entrada ya está confirmada: estos son sus bytes.
    Confirmed(Vec<u8>),
    /// No se pudo. Lleva un código estable.
    Error(String),
    /// Resumen de la lista.
    Summary(Summary),
    /// Bytes de un cambio de testigos.
    WitnessSet(Vec<u8>),
    /// Identificadores, en orden. Vacío si no hay más.
    Ids(Vec<[u8; 32]>),
    /// Un trozo de una entrada.
    Part {
        /// Tamaño de la entrada entera.
        total: u32,
        /// Los bytes desde el que se pidió.
        bytes: Vec<u8>,
    },
    /// No tengo lo que pides.
    Missing,
}

impl Request {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Self::Hello(pass) => {
                out.push(1);
                pass.encode(&mut out);
            }
            Self::Sign(raw) => {
                out.push(2);
                out.extend_from_slice(raw);
            }
            Self::Confirmed(raw) => {
                out.push(3);
                out.extend_from_slice(raw);
            }
            Self::Summary => out.push(4),
            Self::WitnessSet(number) => {
                out.push(5);
                out.extend_from_slice(&number.to_be_bytes());
            }
            Self::Ids { below, after } => {
                out.push(6);
                out.extend_from_slice(&below.to_be_bytes());
                out.extend_from_slice(after);
            }
            Self::Entry { id, offset } => {
                out.push(7);
                out.extend_from_slice(id);
                out.extend_from_slice(&offset.to_be_bytes());
            }
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let (kind, rest) = bytes.split_first()?;
        match kind {
            1 => Pass::decode(rest).map(Self::Hello),
            4 if rest.is_empty() => Some(Self::Summary),
            5 => Some(Self::WitnessSet(i64::from_be_bytes(rest.try_into().ok()?))),
            6 => {
                let (below, after) = rest.split_first_chunk()?;
                Some(Self::Ids {
                    below: i64::from_be_bytes(*below),
                    after: after.try_into().ok()?,
                })
            }
            7 => {
                let (id, offset) = rest.split_first_chunk()?;
                Some(Self::Entry {
                    id: *id,
                    offset: u32::from_be_bytes(offset.try_into().ok()?),
                })
            }
            2 => Some(Self::Sign(rest.to_vec())),
            3 => Some(Self::Confirmed(rest.to_vec())),
            _ => None,
        }
    }
}

impl Reply {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Self::Hello(pass) => {
                out.push(1);
                pass.encode(&mut out);
            }
            Self::Done => out.push(2),
            Self::Signed { set, signature } => {
                out.push(3);
                out.extend_from_slice(&set.to_be_bytes());
                out.extend_from_slice(signature);
            }
            Self::Confirmed(raw) => {
                out.push(4);
                out.extend_from_slice(raw);
            }
            Self::Error(code) => {
                out.push(5);
                out.extend_from_slice(code.as_bytes());
            }
            Self::Summary(s) => {
                out.push(6);
                out.extend_from_slice(&s.set.to_be_bytes());
                out.extend_from_slice(&s.set_id);
                out.extend_from_slice(&s.digest);
            }
            Self::WitnessSet(raw) => {
                out.push(7);
                out.extend_from_slice(raw);
            }
            Self::Ids(ids) => {
                out.push(8);
                out.extend_from_slice(ids.as_flattened());
            }
            Self::Part { total, bytes } => {
                out.push(9);
                out.extend_from_slice(&total.to_be_bytes());
                out.extend_from_slice(bytes);
            }
            Self::Missing => out.push(10),
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let (kind, rest) = bytes.split_first()?;
        match kind {
            1 => Pass::decode(rest).map(Self::Hello),
            2 if rest.is_empty() => Some(Self::Done),
            3 => {
                let (set, signature) = rest.split_first_chunk()?;
                Some(Self::Signed {
                    set: i64::from_be_bytes(*set),
                    signature: signature.try_into().ok()?,
                })
            }
            4 => Some(Self::Confirmed(rest.to_vec())),
            // El código acaba en errores y pantallas de este nodo: solo su alfabeto.
            5 if (1..=64).contains(&rest.len())
                && rest
                    .iter()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || *b == b'_') =>
            {
                String::from_utf8(rest.to_vec()).ok().map(Self::Error)
            }
            6 => {
                let (set, rest) = rest.split_first_chunk()?;
                let (set_id, digest) = rest.split_first_chunk()?;
                Some(Self::Summary(Summary {
                    set: i64::from_be_bytes(*set),
                    set_id: *set_id,
                    digest: digest.try_into().ok()?,
                }))
            }
            7 => Some(Self::WitnessSet(rest.to_vec())),
            8 => {
                let (ids, []) = rest.as_chunks::<32>() else {
                    return None;
                };
                Some(Self::Ids(ids.to_vec()))
            }
            9 => {
                let (total, bytes) = rest.split_first_chunk()?;
                Some(Self::Part {
                    total: u32::from_be_bytes(*total),
                    bytes: bytes.to_vec(),
                })
            }
            10 if rest.is_empty() => Some(Self::Missing),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use social_crypto::SecretKey32;

    use super::*;

    const NOW: i64 = 1_790_000_000;

    fn pass() -> Pass {
        let key = SigningKey::from_seed(&SecretKey32::from_bytes([9; 32]));
        Pass::new(&key, &[1; 32], NOW)
    }

    #[test]
    fn a_pass_is_for_one_connection_and_one_day() {
        let pass = pass();
        assert!(pass.is_valid(&[1; 32], NOW));
        assert!(pass.is_valid(&[1; 32], NOW + PASS_VALIDITY));
        // Copiarla desde otra conexión no sirve.
        assert!(!pass.is_valid(&[2; 32], NOW));
        assert!(!pass.is_valid(&[1; 32], NOW + PASS_VALIDITY + 1));
        // Una vigencia más larga de lo permitido, tampoco.
        assert!(!pass.is_valid(&[1; 32], NOW - CLOCK_SKEW - 1));
        let mut longer = pass.clone();
        longer.expires_at += 1;
        assert!(!longer.is_valid(&[1; 32], NOW));
        let mut other = pass;
        other.node = SigningKey::from_seed(&SecretKey32::from_bytes([8; 32]))
            .verifying_key()
            .to_bytes();
        assert!(!other.is_valid(&[1; 32], NOW));
    }

    #[test]
    fn messages_survive_and_garbage_does_not() {
        for m in [
            Request::Hello(pass()),
            Request::Sign(b"{}".to_vec()),
            Request::Confirmed(b"{}".to_vec()),
            Request::Summary,
            Request::WitnessSet(2),
            Request::Ids {
                below: 3,
                after: [5; 32],
            },
            Request::Entry {
                id: [6; 32],
                offset: 7,
            },
        ] {
            assert_eq!(Request::decode(&m.encode()), Some(m));
        }
        for m in [
            Reply::Hello(pass()),
            Reply::Done,
            Reply::Signed {
                set: 3,
                signature: [4; 64],
            },
            Reply::Confirmed(b"{}".to_vec()),
            Reply::Error("E_CODE_USED".to_owned()),
            Reply::Summary(Summary {
                set: 2,
                set_id: [1; 32],
                digest: [2; 32],
            }),
            Reply::WitnessSet(b"{}".to_vec()),
            Reply::Ids(vec![[1; 32], [2; 32]]),
            Reply::Part {
                total: 9,
                bytes: b"{}".to_vec(),
            },
            Reply::Missing,
        ] {
            assert_eq!(Reply::decode(&m.encode()), Some(m));
        }
        for bytes in [&[][..], &[0], &[1], &[1; 40], &[9, 1]] {
            assert_eq!(Request::decode(bytes), None);
            assert_eq!(Reply::decode(bytes), None);
        }
        for bytes in [&[4, 0][..], &[5; 8], &[6; 40], &[7; 36]] {
            assert_eq!(Request::decode(bytes), None);
        }
        for bytes in [&[6; 72][..], &[8; 34], &[9; 4], &[10, 0]] {
            assert_eq!(Reply::decode(bytes), None);
        }
        for bytes in [&[2, 0][..], &[3; 72], &[5], b"\x05E_\x1b[31m", &[5; 80]] {
            assert_eq!(Reply::decode(bytes), None);
        }
    }
}
