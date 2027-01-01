//! Ejecuta los vectores dorados de `spec/vectors/` contra el núcleo nativo
//! (`pnpm test:vectors`) y comprueba que el generador no ha derivado.

use social_core::vectors::{generate_envelope_suite, generate_validation_suite, run_suite};

const ENVELOPE: &str = include_str!("../../../spec/vectors/envelope.json");
const VALIDATION: &str = include_str!("../../../spec/vectors/validation.json");

#[test]
fn envelope_vectors_pass() {
    let report = run_suite(ENVELOPE);
    assert!(report.ok(), "fallos: {:#?}", report.failures);
    assert_eq!(report.passed, 33);
}

/// Si esto falla, alguien cambió el núcleo de forma que los vectores ya no coinciden.
/// Regenerar los vectores (`pnpm vectors:gen`) es un cambio de protocolo y exige ADR.
#[test]
fn envelope_vectors_have_not_drifted() {
    let generated = generate_envelope_suite();
    assert!(generated.is_ok(), "{generated:?}");
    assert!(
        generated.as_deref() == Ok(ENVELOPE.replace("\r\n", "\n").as_str()),
        "spec/vectors/envelope.json no coincide con el generador"
    );
}

#[test]
fn validation_vectors_pass() {
    let report = run_suite(VALIDATION);
    assert!(report.ok(), "fallos: {:#?}", report.failures);
    assert_eq!(report.passed, 74);
}

#[test]
fn validation_vectors_have_not_drifted() {
    let generated = generate_validation_suite();
    assert!(generated.is_ok(), "{generated:?}");
    assert!(
        generated.as_deref() == Ok(VALIDATION.replace("\r\n", "\n").as_str()),
        "spec/vectors/validation.json no coincide con el generador"
    );
}

/// Cada código de error tiene al menos un vector inválido (docs/14 §8).
#[test]
fn every_rejection_rule_has_a_vector() {
    use social_core::ErrorCode;
    let all = format!("{ENVELOPE}{VALIDATION}{LIST}{INVITE}");
    for code in ErrorCode::ALL {
        assert!(
            all.contains(&format!("\"error\":\"{}\"", code.as_str())),
            "falta un vector para {code}"
        );
    }
}

const ACCOUNT: &str = include_str!("../../../spec/vectors/account.json");

/// Regenerarlos con otro resultado dejaría a la gente sin su cuenta (ADR-040).
#[test]
fn account_vectors_pass_and_have_not_drifted() {
    let report = run_suite(ACCOUNT);
    assert!(report.ok(), "fallos: {:#?}", report.failures);
    assert_eq!(report.passed, 8);
    let generated = social_core::vectors_account::generate_account_suite();
    assert!(
        generated.as_deref() == Ok(ACCOUNT.replace("\r\n", "\n").as_str()),
        "spec/vectors/account.json no coincide con el generador"
    );
}

const INVITE: &str = include_str!("../../../spec/vectors/invite.json");

/// Regenerarlos con otro resultado dejaría sin valor los códigos ya repartidos (ADR-045).
#[test]
fn invite_vectors_pass_and_have_not_drifted() {
    let report = run_suite(INVITE);
    assert!(report.ok(), "fallos: {:#?}", report.failures);
    assert_eq!(report.passed, 12);
    let generated = social_core::vectors_invite::generate_invite_suite();
    assert!(
        generated.as_deref() == Ok(INVITE.replace("\r\n", "\n").as_str()),
        "spec/vectors/invite.json no coincide con el generador"
    );
}

const LIST: &str = include_str!("../../../spec/vectors/list.json");

#[test]
fn list_vectors_pass_and_have_not_drifted() {
    let report = run_suite(LIST);
    assert!(report.ok(), "fallos: {:#?}", report.failures);
    assert_eq!(report.passed, 123);
    let generated = social_core::vectors_list::generate_list_suite();
    assert!(
        generated.as_deref() == Ok(LIST.replace("\r\n", "\n").as_str()),
        "spec/vectors/list.json no coincide con el generador"
    );
}

const IDS: &str = include_str!("../../../spec/vectors/ids.json");

/// Corpus generado: el núcleo nativo recalcula cada `id` (WASM lo hace en `@social/core`).
#[test]
fn id_corpus_passes_and_has_not_drifted() {
    let report = run_suite(IDS);
    assert!(report.ok(), "fallos: {:#?}", report.failures);
    assert_eq!(report.passed, social_core::vectors_ids::CORPUS_SIZE);
    let generated = social_core::vectors_ids::generate_ids_suite();
    assert!(
        generated.as_deref() == Ok(IDS.replace("\r\n", "\n").as_str()),
        "spec/vectors/ids.json no coincide con el generador"
    );
}

const MEMBERSHIP: &str = include_str!("../../../spec/vectors/membership.json");

/// Regenerarlos con otra identidad dejaría a la gente fuera de la lista (ADR-043).
#[test]
fn membership_vectors_pass_and_have_not_drifted() {
    let report = run_suite(MEMBERSHIP);
    assert!(report.ok(), "fallos: {:#?}", report.failures);
    assert_eq!(report.passed, 25);
    let generated = social_core::vectors_membership::generate_membership_suite();
    assert!(
        generated.as_deref() == Ok(MEMBERSHIP.replace("\r\n", "\n").as_str()),
        "spec/vectors/membership.json no coincide con el generador"
    );
}
