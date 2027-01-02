//! Solo para las pruebas de la app: cuentas en la lista con la firma de un testigo inventado.
//! Ninguna versión que se publique lo lleva (`testing`), y ninguna app confía en ese testigo.

use social_core::AccountSecret;
use social_core::list::last_mark;
use social_core::vectors_list::{test_listing, vector_context};
use wasm_bindgen::prelude::*;

use crate::account::{seconds, to_js};

/// Llave del testigo inventado.
#[wasm_bindgen(js_name = testWitness)]
#[must_use]
pub fn test_witness() -> String {
    let context = vector_context();
    let keys = context.witness_sets.values().next();
    keys.and_then(|keys| keys.first())
        .map(social_core::encode_key)
        .unwrap_or_default()
}

/// Entrada confirmada de la cuenta de esas 24 palabras, que vale desde la hora fija anterior a
/// `at`.
///
/// # Errors
/// Si la frase o la hora no valen.
#[wasm_bindgen(js_name = testListing)]
pub fn test_listing_of(phrase: &str, level: u8, at: f64) -> Result<String, JsError> {
    let secret = AccountSecret::from_phrase(phrase).map_err(|e| to_js(&e))?;
    let entry = test_listing(&secret, level.into(), last_mark(seconds(at)?));
    let entry = entry.map_err(|e| to_js(&e))?;
    String::from_utf8(entry).map_err(|e| JsError::new(&e.to_string()))
}
