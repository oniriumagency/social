//! Bytes crudos como prueba de pertenencia: nunca es válida y nunca tumba el proceso.
//! Los pánicos de la biblioteca los recoge `verify_membership` (ADR-041); aquí se buscan
//! desbordamientos de pila, memoria sin límite y bloqueos, que no se pueden recoger.
#![no_main]

use std::sync::Once;

use libfuzzer_sys::fuzz_target;
use social_crypto::verify_membership;

static QUIET: Once = Once::new();

fuzz_target!(|data: &[u8]| {
    // libfuzzer aborta ante cualquier pánico, aunque se recoja después.
    QUIET.call_once(|| std::panic::set_hook(Box::new(|_| {})));
    assert!(!verify_membership(
        &[1; 32], b"scope", &[2; 32], b"signal", data
    ));
});
