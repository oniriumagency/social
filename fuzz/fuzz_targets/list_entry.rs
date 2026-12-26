//! Entradas de la lista de verificación con bytes crudos: nunca entra en pánico, y lo que
//! acepta tiene reglas de llegada que tampoco lo hacen.
#![no_main]

use libfuzzer_sys::fuzz_target;
use social_core::list::{check_entry, check_reception};
use social_core::vectors_list::vector_context;

fuzz_target!(|data: &[u8]| {
    if let Ok(entry) = check_entry(data, &vector_context()) {
        let _ = entry.proof_statement();
        for now in [i64::MIN, 0, i64::MAX] {
            let _ = check_reception(&entry, now);
        }
    }
});
