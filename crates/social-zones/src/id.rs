//! Identificadores de zona.

const CROCKFORD: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";

/// Identificador opaco y estable de una zona (`docs/07` §2).
#[must_use]
pub fn zone_id(source_id: &str) -> String {
    let digest = social_crypto::sha256(source_id.as_bytes());
    let bits = digest[..8]
        .iter()
        .fold(0u64, |acc, b| (acc << 8) | u64::from(*b))
        >> 4;
    let mut out = String::from("z_");
    for i in (0..12).rev() {
        let digit = u8::try_from((bits >> (i * 5)) & 31).unwrap_or(0);
        out.push(char::from(CROCKFORD[usize::from(digit)]));
    }
    out
}
