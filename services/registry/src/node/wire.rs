//! Lo que se dicen dos administradores a través de sus porteros (`docs/08` §3.2). Un byte
//! de tipo y los campos. Todo lo que llega es dato hostil.

use social_core::Json;
use social_crypto::{Signature, SigningKey, VerifyingKey, sha256};
use social_link::{MAX_BODY_BYTES, TransportKey};

/// Vigencia de la autorización de una llave de transporte.
pub const PASS_VALIDITY: i64 = 24 * 3_600;
/// Diferencia admitida entre los relojes de dos nodos.
const CLOCK_SKEW: i64 = 600;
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
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let (kind, rest) = bytes.split_first()?;
        match kind {
            1 => Pass::decode(rest).map(Self::Hello),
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
        ] {
            assert_eq!(Reply::decode(&m.encode()), Some(m));
        }
        for bytes in [&[][..], &[0], &[1], &[1; 40], &[9, 1]] {
            assert_eq!(Request::decode(bytes), None);
            assert_eq!(Reply::decode(bytes), None);
        }
        for bytes in [&[2, 0][..], &[3; 72], &[5], b"\x05E_\x1b[31m", &[5; 80]] {
            assert_eq!(Reply::decode(bytes), None);
        }
    }
}
