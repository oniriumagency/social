//! La lista contra un PostgreSQL real (F1-T28). Llaves, compromisos y pruebas sintéticos.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::sync::Arc;

use common::*;

use social_core::kinds::DAY;
use social_core::list::{
    ACCOUNT_VALIDITY, EPOCH, Group, LEVEL_VALIDITY, MARK, last_mark, next_mark, witness_message,
};
use social_crypto::sha256;
use social_registry::{NoProofs, Outcome, Registry, RegistryError};
use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};

async fn refuse(node: &Registry, raw: &[u8], now: i64) -> &'static str {
    code(node.submit(raw, now).await)
}

fn code<T: std::fmt::Debug>(result: Result<T, RegistryError>) -> &'static str {
    result.unwrap_err().code()
}

#[sqlx::test]
async fn without_a_proof_system_nothing_is_accepted(pool: PgPool) {
    let node = node_with(&pool, &[WITNESS], Arc::new(NoProofs), WITNESS);
    let raw = invite(100, "a", T0);
    assert_eq!(refuse(&node, &raw, T0).await, "E_PROOF_UNAVAILABLE");
    assert_eq!(code(node.import(&raw, T0).await), "E_PROOF_UNAVAILABLE");
    let set = emergency(2, NEW_WITNESS, &[]);
    let applied = node.apply_witness_set(&set, &[], T0).await;
    assert_eq!(code(applied), "E_PROOF_UNAVAILABLE");
    let proposed = node.propose_witness_set(&[pk(NEW_WITNESS)], T0).await;
    assert_eq!(code(proposed), "E_PROOF_UNAVAILABLE");
    assert!(node.ids().await.unwrap().is_empty());
    assert!(node.witness_sets().await.unwrap().is_empty());
}

#[sqlx::test]
async fn an_invitation_and_a_commitment_work_once(pool: PgPool) {
    let node = node(&pool, WITNESS);
    let first = invite(100, "a", T0);
    let raw = accept(&node, &first, T0).await;
    // Repetir la misma petición devuelve lo mismo, también más tarde.
    assert_eq!(accept(&node, &first, T0 + 5 * DAY).await, raw);
    // La misma invitación para otra persona, y la misma persona con otra invitación.
    let other = invite(100, "b", T0);
    assert_eq!(refuse(&node, &other, T0).await, "E_CODE_USED");
    let twice = invite(101, "a", T0);
    assert_eq!(refuse(&node, &twice, T0).await, "E_CODE_USED");
    assert_eq!(node.ids().await.unwrap(), vec![id_of(&raw)]);
}

#[sqlx::test]
async fn a_race_for_one_invitation_has_one_winner(pool: PgPool) {
    let node = Arc::new(node(&pool, WITNESS));
    let tasks: Vec<_> = (0..8)
        .map(|i| {
            let node = Arc::clone(&node);
            let raw = invite(100, &format!("persona {i}"), T0);
            tokio::spawn(async move { node.submit(&raw, T0).await.is_ok() })
        })
        .collect();
    let mut winners = 0;
    for task in tasks {
        winners += u32::from(task.await.unwrap());
    }
    assert_eq!(winners, 1);
    assert_eq!(node.ids().await.unwrap().len(), 1);
}

#[sqlx::test]
async fn only_a_witness_signs_and_only_what_it_may(pool: PgPool) {
    let raw = invite(100, "a", T0);
    let stranger = node(&pool, THIEF);
    assert_eq!(refuse(&stranger, &raw, T0).await, "E_NOT_WITNESS");

    // Nadie de fuera pide un cambio de testigos ni un corte: no llevan firma de nadie.
    let witness = node(&pool, WITNESS);
    let set = entry("witness_set", set_body(2, THIEF, &[]), &[], false);
    assert_eq!(refuse(&witness, &set, T0).await, "E_CLASS_NOT_ACCEPTED");
    let (raws, _, now) = populate(&witness, 3, T0).await;
    let cut = without(raws.last().unwrap(), "confirmation");
    assert_eq!(refuse(&witness, &cut, now).await, "E_CLASS_NOT_ACCEPTED");
    // Sin confirmar no se importa.
    let fresh = invite(200, "b", now);
    assert_eq!(code(witness.import(&fresh, now).await), "E_WITNESS_QUORUM");
}

#[sqlx::test]
async fn an_account_needs_a_group_of_twenty_and_a_valid_proof(pool: PgPool) {
    let node = node(&pool, WITNESS);
    let (_, cuts, now) = populate(&node, 19, T0).await;
    let small = account(&alice(cuts[1], now));
    assert_eq!(refuse(&node, &small, now).await, "E_CUT_TOO_SMALL");
    // Sin cambios no hay corte nuevo.
    let unchanged = node.propose_cut(Group::Level2, now).await.unwrap();
    assert!(unchanged.is_none());
    let soon = node.propose_cut(Group::Level2, now + MARK).await.unwrap();
    assert!(soon.is_none());
    // A las 12 horas se repite, para que la app tenga uno reciente.
    let now = now + 2 * MARK;
    let again = node.propose_cut(Group::Level2, now).await.unwrap().unwrap();
    assert_ne!(id_of(&confirmed(again)), cuts[1]);

    accept(&node, &invite(500, "persona 20", now), now).await;
    let now = next_mark(now) + 60;
    let cut = node.propose_cut(Group::Level2, now).await.unwrap().unwrap();
    let a = alice(id_of(&confirmed(cut)), now);

    let missing = without(&account(&a), "proof");
    assert_eq!(refuse(&node, &missing, now).await, "E_PROOF_MISSING");
    let good = String::from_utf8(account(&a)).unwrap();
    let proof = hex::encode(proof_for(&id_of(good.as_bytes())));
    let wrong = good.replace(&proof, &hex::encode([9u8; 32]));
    let refused = refuse(&node, wrong.as_bytes(), now).await;
    assert_eq!(refused, "E_PROOF_INVALID");
    let unknown = account(&alice(sha256(b"otro corte"), now));
    assert_eq!(refuse(&node, &unknown, now).await, "E_LIST_INCOMPLETE");
    // Un corte de nivel 1 no sirve para el nivel 2.
    let level1 = account(&alice(cuts[0], now));
    assert_eq!(refuse(&node, &level1, now).await, "E_CUT_GROUP");

    accept(&node, good.as_bytes(), now).await;
    for (at, expected) in [
        (a.valid_from - 1, None),
        (a.valid_from, Some(2)),
        (a.valid_from + LEVEL_VALIDITY, Some(1)),
        (a.valid_from + ACCOUNT_VALIDITY, None),
    ] {
        assert_eq!(node.level(&pk(ALICE), at).await.unwrap(), expected);
    }
}

#[sqlx::test]
async fn a_code_belongs_to_one_account_and_can_be_renewed(pool: PgPool) {
    let node = node(&pool, WITNESS);
    let (_, cuts, now) = populate(&node, 20, T0).await;
    accept(&node, &account(&alice(cuts[1], now)), now).await;

    let stolen = account(&Acct {
        account: BOB,
        ..alice(cuts[1], now)
    });
    assert_eq!(refuse(&node, &stolen, now).await, "E_CODE_USED");
    // La misma llave con un segundo código de la época.
    let second = account(&Acct {
        code: "otra persona",
        ..alice(cuts[1], now + MARK)
    });
    assert_eq!(refuse(&node, &second, now).await, "E_CODE_USED");
    // Una renovación con la misma hora de inicio no es posterior.
    let same_time = account(&Acct {
        level: 1,
        ..alice(cuts[0], now)
    });
    assert_eq!(refuse(&node, &same_time, now).await, "E_RENEWAL_ORDER");
    let renewal = account(&alice(cuts[1], now + MARK));
    accept(&node, &renewal, now + MARK).await;
}

#[sqlx::test]
async fn nobody_gets_two_accounts_when_the_epoch_changes(pool: PgPool) {
    let node = node(&pool, WITNESS);
    // Diez días antes de que acabe la época 115.
    let (_, cuts, now) = populate(&node, 20, 116 * EPOCH - 10 * DAY).await;
    let next = |account, now| Acct {
        account,
        epoch: 116,
        code: "alicia 116",
        ..alice(cuts[1], now)
    };
    // Sin el código de la época actual no vale el de la siguiente.
    let early = account(&next(ALICE, now));
    assert_eq!(refuse(&node, &early, now).await, "E_EPOCH_ORDER");
    accept(&node, &account(&alice(cuts[1], now)), now).await;
    let now = now + MARK;
    let other_key = account(&next(BOB, now));
    assert_eq!(refuse(&node, &other_key, now).await, "E_EPOCH_ORDER");
    accept(&node, &account(&next(ALICE, now)), now).await;
}

#[sqlx::test]
async fn a_rotation_moves_the_account_after_72_hours(pool: PgPool) {
    let node = node(&pool, WITNESS);
    let (_, cuts, now) = populate(&node, 20, T0).await;
    let effective_at = last_mark(now) + 13 * MARK;
    let unknown = rotate(BOB, ALICE_NEW, now, effective_at);
    assert_eq!(refuse(&node, &unknown, now).await, "E_ROTATION_REJECTED");
    accept(&node, &account(&alice(cuts[1], now)), now).await;
    accept(&node, &rotate(ALICE, ALICE_NEW, now, effective_at), now).await;
    let second = rotate(ALICE, BOB, now, effective_at);
    assert_eq!(refuse(&node, &second, now).await, "E_ROTATION_REJECTED");

    // Antes, la llave nueva no puede nada, ni con un código distinto.
    let fresh = |now, code| {
        account(&Acct {
            account: ALICE_NEW,
            code,
            ..alice(cuts[1], now)
        })
    };
    for code in ["alicia 115", "otra persona"] {
        assert_eq!(
            refuse(&node, &fresh(now, code), now).await,
            "E_KEY_INACTIVE"
        );
    }
    for (who, at, expected) in [
        (ALICE, effective_at - 1, Some(2)),
        (ALICE_NEW, effective_at - 1, None),
        (ALICE, effective_at, None),
        (ALICE_NEW, effective_at, Some(2)),
    ] {
        assert_eq!(node.level(&pk(who), at).await.unwrap(), expected);
        // Quien no tiene la lista llega a lo mismo con las entradas que se le dan.
        let proof = node.level_proof(&pk(who), at).await.unwrap();
        assert_eq!(proof.as_ref().map(|(level, _)| *level), expected);
        let entries = proof.map(|(_, entries)| entries).unwrap_or_default();
        assert_eq!(proven(&entries, who, at), expected);
    }

    // Después, el corte ya tiene más de 24 horas, pero sigue siendo el último.
    let now = effective_at + 60;
    let old = account(&alice(cuts[1], now));
    assert_eq!(refuse(&node, &old, now).await, "E_KEY_INACTIVE");
    let other_code = fresh(now, "otra persona");
    assert_eq!(refuse(&node, &other_code, now).await, "E_CODE_USED");
    accept(&node, &fresh(now, "alicia 115"), now).await;
}

#[sqlx::test]
async fn a_rotation_can_be_cancelled_only_in_time(pool: PgPool) {
    let node = node(&pool, WITNESS);
    let (_, cuts, now) = populate(&node, 20, T0).await;
    accept(&node, &account(&alice(cuts[1], now)), now).await;
    let effective_at = last_mark(now) + 13 * MARK;
    let rotation = rotate(ALICE, ALICE_NEW, now, effective_at);
    accept(&node, &rotation, now).await;
    let id = id_of(&rotation);
    let late = cancel(ALICE, &id, effective_at);
    assert_eq!(refuse(&node, &late, effective_at).await, "E_ENTRY_WINDOW");
    let now = effective_at - 1;
    let foreign = cancel(BOB, &id, now);
    assert_eq!(refuse(&node, &foreign, now).await, "E_SCHEMA");
    accept(&node, &cancel(ALICE, &id, now), now).await;
    let level = node.level(&pk(ALICE), effective_at).await.unwrap();
    assert_eq!(level, Some(2));
    let level = node.level(&pk(ALICE_NEW), effective_at).await.unwrap();
    assert_eq!(level, None);

    // La llave nueva quedó gastada; con otra sí se puede pedir de nuevo.
    let now = effective_at + 60;
    let effective_at = last_mark(now) + 13 * MARK;
    let burned = rotate(ALICE, ALICE_NEW, now, effective_at);
    assert_eq!(refuse(&node, &burned, now).await, "E_ROTATION_REJECTED");
    let alone = account(&Acct {
        account: ALICE_NEW,
        code: "otra persona",
        ..alice(cuts[1], now)
    });
    assert_eq!(refuse(&node, &alone, now).await, "E_KEY_INACTIVE");
    accept(&node, &rotate(ALICE, BOB, now, effective_at), now).await;
}

/// Importa en el orden dado y reintenta lo que esperaba a otra entrada.
async fn import_all(node: &Registry, mut raws: Vec<Vec<u8>>, now: i64) {
    while !raws.is_empty() {
        let before = raws.len();
        let mut waiting = Vec::new();
        for raw in raws {
            match node.import(&raw, now).await {
                Ok(_) => {}
                Err(e) if matches!(e.code(), "E_LIST_INCOMPLETE" | "E_CUT_CONTINUITY") => {
                    waiting.push(raw);
                }
                Err(e) => panic!("{e}"),
            }
        }
        assert!(waiting.len() < before, "no avanza");
        raws = waiting;
    }
}

#[sqlx::test]
async fn nodes_converge_in_any_order(_: PgPoolOptions, options: PgConnectOptions) {
    let witness = peer(&options, "testigo", WITNESS).await;
    let (mut raws, cuts, now) = populate(&witness, 20, T0).await;
    let effective_at = last_mark(now) + 13 * MARK;
    let rotation = rotate(ALICE, ALICE_NEW, now, effective_at);
    for raw in [
        account(&alice(cuts[1], now)),
        rotation.clone(),
        cancel(ALICE, &id_of(&rotation), now),
        rotate(ALICE, BOB, now, effective_at),
        invite(300, "persona 300", now),
    ] {
        raws.push(accept(&witness, &raw, now).await);
    }
    let expected = witness.ids().await.unwrap();
    assert_eq!(expected.len(), raws.len());

    for schema in ["al_reves", "mezclado"] {
        if schema == "al_reves" {
            raws.reverse();
        } else {
            raws.sort_by_key(|raw| sha256(raw));
        }
        let other = peer(&options, schema, THIEF).await;
        import_all(&other, raws.clone(), now).await;
        assert_eq!(other.ids().await.unwrap(), expected, "{schema}");
        for at in [effective_at - 1, effective_at] {
            for who in [ALICE, ALICE_NEW, BOB] {
                let (a, b) = (
                    other.level(&pk(who), at).await,
                    witness.level(&pk(who), at).await,
                );
                assert_eq!(a.unwrap(), b.unwrap());
            }
        }
        let bob = other.level(&pk(BOB), effective_at).await.unwrap();
        assert_eq!(bob, Some(2));
        assert!(!other.import(&raws[0], now).await.unwrap());
    }
}

/// Las firmas de los testigos no bastan sin la prueba: si bastaran, podrían inventar
/// cuentas. Solo una cuenta ya vencida puede llegar sin ella.
#[sqlx::test]
async fn witnesses_cannot_vouch_for_a_missing_proof(_: PgPoolOptions, options: PgConnectOptions) {
    let witness = peer(&options, "testigo", WITNESS).await;
    let (raws, cuts, now) = populate(&witness, 20, T0).await;
    let a = alice(cuts[1], now);
    let raw = accept(&witness, &account(&a), now).await;
    let stripped = without(&raw, "proof");
    let other = peer(&options, "otro", THIEF).await;
    import_all(&other, raws, now).await;
    assert_eq!(code(other.import(&stripped, now).await), "E_PROOF_MISSING");
    let later = a.valid_from + ACCOUNT_VALIDITY;
    assert!(other.import(&stripped, later).await.unwrap());
}

#[sqlx::test]
async fn a_new_witness_set_retires_the_old_one(_: PgPoolOptions, options: PgConnectOptions) {
    let old = peer(&options, "anterior", WITNESS).await;
    let kept = accept(&old, &invite(100, "a", T0), T0).await;
    let new = peer(&options, "nuevo", NEW_WITNESS).await;
    let set = old.propose_witness_set(&[pk(NEW_WITNESS)], T0).await;
    let set = confirmed(set.unwrap());
    let ids = old.ids().await.unwrap();

    // El testigo anterior ya no firma.
    let next = invite(101, "b", T0);
    assert_eq!(refuse(&old, &next, T0).await, "E_NOT_WITNESS");
    // Al otro nodo le falta una entrada: primero la recibe y después cambia de testigos.
    let early = new.apply_witness_set(&set, &ids, T0).await;
    assert_eq!(code(early), "E_LIST_INCOMPLETE");
    let lying = new.apply_witness_set(&set, &[], T0).await;
    assert_eq!(code(lying), "E_DIGEST_MISMATCH");
    new.import(&kept, T0).await.unwrap();
    assert!(new.apply_witness_set(&set, &ids, T0).await.unwrap());
    assert!(!new.apply_witness_set(&set, &ids, T0).await.unwrap());
    let raw = accept(&new, &next, T0).await;
    assert!(old.import(&raw, T0).await.unwrap());
    // Lo ocupado antes del cambio sigue ocupado.
    let reused = invite(100, "c", T0);
    assert_eq!(refuse(&new, &reused, T0).await, "E_CODE_USED");
    assert_eq!(old.ids().await.unwrap(), new.ids().await.unwrap());
}

/// Roban el equipo del testigo: el ladrón nombra cuatro testigos suyos y confirma una
/// entrada. La llave de emergencia gana en los dos órdenes de llegada (ADR-034).
#[sqlx::test]
async fn the_emergency_key_beats_a_stolen_witness(_: PgPoolOptions, options: PgConnectOptions) {
    let stolen = peer(&options, "robado", WITNESS).await;
    let good = accept(&stolen, &invite(100, "a", T0), T0).await;
    let ids = stolen.ids().await.unwrap();
    let owner_set = emergency(2, NEW_WITNESS, &ids);
    let bad = accept(&stolen, &invite(101, "b", T0), T0).await;
    let bad_ids = stolen.ids().await.unwrap();
    let thief_keys = [pk(THIEF), pk(50), pk(51), pk(52)];
    let thief_set = stolen.propose_witness_set(&thief_keys, T0).await;
    let thief_set = confirmed(thief_set.unwrap());

    let mut lists = Vec::new();
    for schema in ["ladron_antes", "ladron_despues"] {
        let other = peer(&options, schema, NEW_WITNESS).await;
        other.import(&good, T0).await.unwrap();
        if schema == "ladron_antes" {
            other.import(&bad, T0).await.unwrap();
            other
                .apply_witness_set(&thief_set, &bad_ids, T0)
                .await
                .unwrap();
            assert!(other.apply_witness_set(&owner_set, &ids, T0).await.unwrap());
        } else {
            other.apply_witness_set(&owner_set, &ids, T0).await.unwrap();
        }
        let refused = other.import(&bad, T0).await;
        assert_eq!(code(refused), "E_WITNESS_SET_RETIRED");
        let refused = other.apply_witness_set(&thief_set, &bad_ids, T0).await;
        assert_eq!(code(refused), "E_WITNESS_SET_SUCCESSOR");
        // El testigo nuevo puede volver a firmar la invitación que el ladrón gastó.
        accept(&other, &invite(101, "c", T0), T0).await;
        lists.push(other.ids().await.unwrap());
        assert_eq!(other.witness_sets().await.unwrap(), vec![owner_set.clone()]);
    }
    assert_eq!(lists[0], lists[1]);
}

#[sqlx::test]
async fn with_several_witnesses_each_one_signs_once(pool: PgPool) {
    let set = [WITNESS, 60, 61, 62];
    let node = node_with(&pool, &set, Arc::new(TestProofs), WITNESS);
    let raw = invite(100, "a", T0);
    let first = node.submit(&raw, T0).await.unwrap();
    assert!(matches!(first, Outcome::Signed { set: 1, .. }));
    assert_eq!(node.submit(&raw, T0).await.unwrap(), first);
    let other = invite(100, "b", T0);
    assert_eq!(refuse(&node, &other, T0).await, "E_CODE_USED");
    // Una firma no confirma nada.
    assert!(node.ids().await.unwrap().is_empty());
    // Tras firmar un cambio de testigos, ya no firma nada más.
    let set = node.propose_witness_set(&[pk(NEW_WITNESS)], T0).await;
    assert!(matches!(set.unwrap(), Outcome::Signed { set: 1, .. }));
    let late = invite(101, "c", T0);
    assert_eq!(refuse(&node, &late, T0).await, "E_WITNESS_SET_RETIRED");
}

/// Solo pasa si más de dos tercios de los testigos hacen trampa. Las dos entradas quedan
/// como prueba, y todos los nodos se quedan con lo mismo sin importar el orden.
#[sqlx::test]
async fn contradictions_end_the_same_in_every_node(_: PgPoolOptions, options: PgConnectOptions) {
    let mut raws = Vec::new();
    for (schema, who) in [("cara", "a"), ("cruz", "b")] {
        let cheater = peer(&options, schema, WITNESS).await;
        raws.push(accept(&cheater, &invite(100, who, T0), T0).await);
    }
    let admin = PgPool::connect_with(options.clone()).await.unwrap();
    let mut claims = Vec::new();
    for schema in ["uno", "dos"] {
        let node = peer(&options, schema, WITNESS).await;
        for raw in &raws {
            assert!(node.import(raw, T0).await.unwrap());
        }
        raws.reverse();
        assert_eq!(node.ids().await.unwrap().len(), 2);
        let third = invite(100, "c", T0);
        assert_eq!(refuse(&node, &third, T0).await, "E_CODE_USED");
        let query = format!("SELECT slot, value FROM {schema}.claims ORDER BY slot");
        let rows: Vec<(Vec<u8>, Vec<u8>)> = sqlx::query_as(sqlx::AssertSqlSafe(query))
            .fetch_all(&admin)
            .await
            .unwrap();
        claims.push(rows);
    }
    assert_eq!(claims[0].len(), 3);
    assert_eq!(claims[0], claims[1]);
}

/// El identificador no cubre la prueba: una copia estropeada no puede ocupar el sitio de la
/// buena, ni un testigo firma una que no comprobó.
#[sqlx::test]
async fn a_copy_with_a_bad_proof_harms_nobody(_: PgPoolOptions, options: PgConnectOptions) {
    let witness = peer(&options, "testigo", WITNESS).await;
    let (raws, cuts, now) = populate(&witness, 20, T0).await;
    let raw = accept(&witness, &account(&alice(cuts[1], now)), now).await;
    let proof = hex::encode(proof_for(&id_of(&raw)));
    let text = String::from_utf8(raw.clone()).unwrap();
    let bad = text.replace(&proof, &hex::encode([9u8; 32])).into_bytes();

    // Al aplicar un cambio de testigos con la copia mala en espera, se descarta y vale la
    // buena que llegue después.
    let other = peer(&options, "otro", THIEF).await;
    import_all(&other, raws, now).await;
    other.stage(&bad, &id_of(&raw)).await.unwrap();
    let ids = witness.ids().await.unwrap();
    let set = emergency(2, NEW_WITNESS, &ids);
    let applied = other.apply_witness_set(&set, &ids, now).await;
    assert_eq!(code(applied), "E_PROOF_INVALID");
    assert_eq!(other.missing(&ids, 2).await.unwrap(), vec![id_of(&raw)]);
    other.stage(&raw, &id_of(&raw)).await.unwrap();
    assert!(other.apply_witness_set(&set, &ids, now).await.unwrap());
}

/// Con varios testigos, repetir una petición ya firmada con otra prueba no da otra firma.
#[sqlx::test]
async fn a_signed_entry_needs_its_proof_every_time(o: PgPoolOptions, options: PgConnectOptions) {
    let pool = o.connect_with(options.clone()).await.unwrap();
    let alone = peer(&options, "solo", WITNESS).await;
    let (raws, cuts, now) = populate(&alone, 20, T0).await;
    // La misma lista, confirmada por los dos testigos.
    let set = [WITNESS, 60];
    let node = node_with(&pool, &set, Arc::new(TestProofs), WITNESS);
    for raw in &raws {
        let raw = without(raw, "confirmation");
        let message = witness_message(1, &id_of(&raw));
        let signatures = set.map(|w| (pk(w), key(w).sign(&message).to_bytes()));
        let raw = node.confirm(&raw, 1, signatures.to_vec()).unwrap();
        assert!(node.import(&raw, now).await.unwrap());
    }
    let good = account(&alice(cuts[1], now));
    let first = node.submit(&good, now).await.unwrap();
    assert_eq!(node.submit(&good, now).await.unwrap(), first);
    let missing = without(&good, "proof");
    assert_eq!(refuse(&node, &missing, now).await, "E_PROOF_MISSING");
}
