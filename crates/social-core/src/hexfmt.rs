use crate::{CoreError, ErrorCode};

/// Decodifica hexadecimal en minúsculas de exactamente `N` bytes (`docs/06` §1).
pub(crate) fn decode_fixed<const N: usize>(s: &str, field: &str) -> Result<[u8; N], CoreError> {
    let ok = s.len() == N * 2
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    if !ok {
        return Err(CoreError::new(
            ErrorCode::Schema,
            format!(
                "{field}: se esperaban {} caracteres hexadecimales en minúsculas",
                N * 2
            ),
        ));
    }
    let mut out = [0u8; N];
    hex::decode_to_slice(s, &mut out)
        .map_err(|_| CoreError::new(ErrorCode::Schema, format!("{field}: hexadecimal inválido")))?;
    Ok(out)
}

/// Lee una llave pública de 64 caracteres hexadecimales en minúsculas. No comprueba que sea
/// un punto de la curva: eso lo hace la validación del evento.
///
/// # Errors
/// `E_SCHEMA` si no tiene esa forma.
pub fn decode_key(s: &str) -> Result<[u8; 32], CoreError> {
    decode_fixed(s, "key")
}

/// Escribe una llave pública en hexadecimal en minúsculas.
#[must_use]
pub fn encode_key(key: &[u8; 32]) -> String {
    hex::encode(key)
}
