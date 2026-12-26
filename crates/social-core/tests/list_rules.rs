//! Propiedades de la lista de verificación (`docs/06` §11) sobre sus vectores dorados.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::LazyLock;

use proptest::prelude::*;
use social_core::list::{
    AccountRecord, Entry, Group, MARK, MAX_CUT_BYTES, RotationRecord, check_entry, check_reception,
    check_witness_set_replacement, confirmed_digest, level_at, next_mark,
};
use social_core::vectors_list::{MemoryListContext, vector_context};
use social_core::{ErrorCode, Json};

const LIST: &str = include_str!("../../../spec/vectors/list.json");

fn entries(list: &str) -> Vec<(String, String)> {
    let Json::Object(suite) = Json::parse(LIST.as_bytes()).unwrap() else {
        panic!("suite");
    };
    suite[list]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| {
            let v = v.as_object().unwrap();
            let text = |k: &str| v[k].as_str().unwrap().to_owned();
            (text("name"), text("entry"))
        })
        .collect()
}

/// Contexto y entradas válidas ya comprobadas: se preparan una vez para todos los casos.
static CONTEXT: LazyLock<MemoryListContext> = LazyLock::new(vector_context);
static VALID: LazyLock<Vec<(String, Entry)>> = LazyLock::new(|| {
    entries("valid")
        .into_iter()
        .map(|(_, raw)| {
            let entry = check_entry(raw.as_bytes(), &*CONTEXT).unwrap();
            (raw, entry)
        })
        .collect()
});

/// Cambiar o quitar la prueba no cambia el identificador: por eso la misma entrada con
/// otra codificación de la prueba no cuenta dos veces (ADR-030, punto 2).
#[test]
fn proof_is_outside_the_id() {
    let mut seen = 0;
    for (name, raw) in entries("valid") {
        if !raw.contains("\"proof\":\"00ff\"") {
            continue;
        }
        seen += 1;
        let ctx = vector_context();
        let id = *check_entry(raw.as_bytes(), &ctx).unwrap().id();
        for other in ["\"proof\":\"01\",", ""] {
            let changed = raw.replacen("\"proof\":\"00ff\",", other, 1);
            let entry = check_entry(changed.as_bytes(), &ctx).unwrap();
            assert_eq!(*entry.id(), id, "{name}");
            assert!(entry.proof_statement().is_some());
        }
    }
    assert_eq!(seen, 2);
}

/// Lo que demuestra una cuenta queda ligado a toda la entrada y al grupo de su nivel.
#[test]
fn account_statement_binds_the_entry() {
    let ctx = vector_context();
    let (_, raw) = entries("valid")
        .into_iter()
        .find(|(n, _)| n == "cuenta de nivel 2 con prueba")
        .unwrap();
    let entry = check_entry(raw.as_bytes(), &ctx).unwrap();
    let statement = entry.proof_statement().unwrap();
    assert_eq!(statement.signal, *entry.id());
    assert_eq!(statement.group, Group::Level2);
    assert_eq!(statement.scope, "social/v1/acct/0/epoch/115");
}

#[test]
fn oversized_input_is_rejected_before_parsing() {
    let bytes = vec![b'x'; MAX_CUT_BYTES + 1];
    let code = check_entry(&bytes, &vector_context()).unwrap_err().code;
    assert_eq!(code, ErrorCode::EntryTooLarge);
}

#[test]
fn confirmed_digest_ignores_order_and_repeats() {
    let (a, b) = ([1; 32], [2; 32]);
    assert_eq!(confirmed_digest(&[a, b]), confirmed_digest(&[b, a, b]));
    assert_ne!(confirmed_digest(&[a, b]), confirmed_digest(&[a]));
}

/// Dos rotaciones hacia la misma llave incumplen la lista: el resultado es el mismo en
/// cualquier orden, y sin nivel. Una cadena normal hereda, también en cualquier orden.
#[test]
fn level_does_not_depend_on_rotation_order() {
    let record = |n: u8, level| AccountRecord {
        account: [n; 32],
        level,
        valid_from: 0,
        level_until: Some(1_000),
        valid_until: 1_000,
    };
    let rotation = |from: u8, to: u8, effective_at| RotationRecord {
        account: [from; 32],
        new_account: [to; 32],
        effective_at,
    };
    let entries = [record(1, 3), record(2, 2)];
    let clash = [rotation(1, 9, 10), rotation(2, 9, 20)];
    let chain = [rotation(1, 8, 10), rotation(8, 9, 20)];
    for (rotations, at, expected) in [
        (clash, 30, None),
        (clash, 15, Some(3)),
        (chain, 30, Some(3)),
        ([rotation(9, 9, 5), rotation(9, 9, 5)], 1, None),
    ] {
        let mut reversed = rotations;
        reversed.reverse();
        assert_eq!(level_at(&[9; 32], at, &entries, &rotations), expected);
        assert_eq!(level_at(&[9; 32], at, &entries, &reversed), expected);
    }
    // Un ciclo de datos hostiles termina.
    let cycle = [rotation(1, 2, 10), rotation(2, 1, 10)];
    assert_eq!(level_at(&[1; 32], 30, &entries, &cycle), None);
}

/// La llave de emergencia no nombra el conjunto que sigue a uno de cuatro testigos, aunque
/// en medio haya otro más pequeño. Si no hubo cuatro, sirve más de una vez.
#[test]
fn emergency_needs_small_previous_sets() {
    let (_, raw) = entries("invalid")
        .into_iter()
        .find(|(n, _)| n == "cambio de emergencia cuando ya hubo cuatro testigos")
        .unwrap();
    let base = vector_context();
    let (one, four) = (&base.witness_sets[&1], &base.witness_sets[&2]);
    for (first, second, expected) in [
        (one, one, None),
        (&four[..3].to_vec(), one, None),
        (four, one, Some(ErrorCode::WitnessSetSuccessor)),
        (one, four, Some(ErrorCode::WitnessSetSuccessor)),
    ] {
        let mut ctx = base.clone();
        ctx.witness_sets = [(1, first.clone()), (2, second.clone())].into();
        let got = check_entry(raw.as_bytes(), &ctx).err().map(|e| e.code);
        assert_eq!(got, expected);
    }
}

/// Quien robe el equipo del único testigo puede nombrar cuatro llaves suyas en el conjunto
/// 2. La emergencia con ese número se acepta y lo sustituye, también en un nodo que ya
/// tiene el conjunto del ladrón y otros posteriores (ADR-034, punto 4).
#[test]
fn a_thief_cannot_disable_the_emergency_key() {
    let find = |name: &str| {
        let (_, raw) = entries("valid")
            .into_iter()
            .find(|(n, _)| n == name)
            .unwrap();
        raw
    };
    let thief = find("cambio de testigos confirmado por el conjunto anterior");
    let owner = find("cambio de testigos con la llave de emergencia");
    let mut ctx = vector_context();
    let four = ctx.witness_sets[&2].clone();
    assert_eq!(four.len(), 4);
    ctx.witness_sets.insert(3, four);
    let thief = check_entry(thief.as_bytes(), &ctx).unwrap();
    let owner = check_entry(owner.as_bytes(), &ctx).unwrap();
    assert!(check_witness_set_replacement(&thief, &owner).is_ok());
    assert!(check_witness_set_replacement(&owner, &thief).is_err());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// Cambiar cualquier byte de una entrada firmada la invalida, salvo dentro de la
    /// prueba, que se comprueba aparte y no cambia el identificador. Un corte y un cambio
    /// de testigos no llevan firma propia: los protege su identificador.
    #[test]
    fn any_byte_change_is_rejected(
        which in any::<prop::sample::Index>(),
        pos in any::<prop::sample::Index>(),
        delta in 1u8..=255,
    ) {
        let (raw, original) = &VALID[which.index(VALID.len())];
        let mut wire = raw.clone().into_bytes();
        let i = pos.index(wire.len());
        wire[i] = wire[i].wrapping_add(delta);
        if let Ok(entry) = check_entry(&wire, &*CONTEXT) {
            prop_assert_eq!(entry.id(), original.id());
            prop_assert_ne!(entry.proof(), original.proof());
        }
    }

    /// La hora fija siguiente es posterior, múltiplo de 6 horas y la más cercana.
    #[test]
    fn next_mark_is_the_nearest_later_mark(t in 0i64..4_000_000_000) {
        let mark = next_mark(t);
        prop_assert!(mark > t && mark - t <= MARK && mark % MARK == 0);
    }

    /// Ninguna hora de llegada provoca un desbordamiento.
    #[test]
    fn reception_never_panics(now in any::<i64>()) {
        for (_, entry) in VALID.iter() {
            let _ = check_reception(entry, now);
        }
    }
}
