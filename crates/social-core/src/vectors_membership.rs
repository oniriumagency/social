//! Vectores dorados del alta (`spec/vectors/membership.json`, ADR-043): qué identidad anónima
//! le toca a cada cuenta, qué entrada sale de cada corte y cuánto espera quien se acaba de
//! inscribir. Si la identidad cambia, la gente pierde su sitio en la lista.
//!
//! La prueba no sale igual dos veces, así que no está en el archivo: al ejecutarlos se hace
//! una de verdad y se compara el `id`, que no la cubre. Los secretos son públicos y solo de
//! prueba.

use std::collections::BTreeMap;

use social_crypto::{SecretKey32, membership_root};

use crate::account::{AccountError, AccountSecret, PhraseLanguage};
use crate::list::{EPOCH, EPOCH_OVERLAP, Group, account_scope, check_entry};
use crate::vectors::SuiteReport;
use crate::vectors_list::{
    M0, MemoryListContext, NOW, ROOT_INVITER, account_body, commitments, confirm, cut_body, entry,
    hx, key, obj, pk, with,
};
use crate::{
    CoreError, ErrorCode, Invite, Json, account_wait, check_confirmed_account, offer_from_root,
};

const WITNESS: u8 = 10;
const PERSON: [u8; 32] = [0x7f; 32];

fn internal(e: AccountError) -> CoreError {
    match e {
        AccountError::Core(e) => e,
        AccountError::Crypto(e) => CoreError::new(ErrorCode::Schema, e.code()),
    }
}

fn person() -> AccountSecret {
    AccountSecret::from_secret(SecretKey32::from_bytes(PERSON))
}

/// Corte de la hora `as_of` con `others` compromisos sintéticos y, si `member`, el de la persona.
fn cut(group: Group, others: usize, member: bool, as_of: i64) -> Result<Json, CoreError> {
    let mut list = commitments(others);
    if member {
        list.push(person().membership().map_err(internal)?.commitment());
    }
    list.sort_unstable();
    let root = membership_root(&list).map_err(|e| internal(e.into()))?;
    let body = cut_body(group, 1, as_of, None, 0);
    let body = with(&body, "root", Some(hx(&root)));
    let list = list.iter().map(|c| hx(c)).collect();
    let body = with(&body, "commitments", Some(Json::Array(list)));
    Ok(entry("cut", &body, &[]))
}

struct Case {
    name: &'static str,
    cut: Json,
    now: i64,
    last_epoch: Option<i64>,
}

fn case(name: &'static str, cut: Json, now: i64, last_epoch: Option<i64>) -> Case {
    Case {
        name,
        cut,
        now,
        last_epoch,
    }
}

fn case_json(case: &Case, rest: Vec<(&str, Json)>) -> Json {
    let mut pairs = vec![
        ("name", case.name.into()),
        ("now", Json::Int(case.now)),
        ("cut", case.cut.clone()),
    ];
    if let Some(epoch) = case.last_epoch {
        pairs.push(("last_epoch", Json::Int(epoch)));
    }
    pairs.extend(rest);
    obj(pairs)
}

/// La entrada que debe salir, escrita aparte de la implementación.
fn expected(cut: &Json, level: i64, epoch: i64, valid_from: i64) -> Result<Json, CoreError> {
    let person = person();
    let field = |o: &Json, name: &str| o.as_object().and_then(|o| o.get(name)).cloned();
    let code = person
        .membership()
        .map_err(internal)?
        .code(account_scope(epoch).as_bytes());
    let mut body = account_body(level, epoch, valid_from);
    for (name, value) in [
        ("account", Some(hx(&person.account().map_err(internal)?))),
        ("cut", field(cut, "id")),
        ("code", Some(hx(&code))),
    ] {
        body = with(&body, name, value);
    }
    let unsigned = entry("account", &body, &[]);
    let id = field(&unsigned, "id")
        .and_then(|id| id.as_str().map(crate::decode_key))
        .transpose()?
        .unwrap_or_default();
    let signature = person.sign_entry(&id).map_err(internal)?;
    let sigs = Json::Array(vec![hx(&signature)]);
    Ok(confirm(&with(&unsigned, "sigs", Some(sigs)), 1, &[WITNESS]))
}

/// Genera `spec/vectors/membership.json` (`pnpm vectors:gen`).
///
/// # Errors
/// Solo si la derivación falla, que no puede ocurrir.
pub fn generate_membership_suite() -> Result<String, CoreError> {
    let epoch = M0.div_euclid(EPOCH);
    let end = (epoch + 1) * EPOCH;
    let late = end - EPOCH_OVERLAP;
    let person = person();
    let identity = person.membership().map_err(internal)?;
    let phrase = person.phrase(PhraseLanguage::Spanish).map_err(internal)?;
    let at = M0 - 12 * 3_600;
    let signed = |group, others, member, as_of| {
        Ok::<_, CoreError>(confirm(&cut(group, others, member, as_of)?, 1, &[WITNESS]))
    };
    let second = signed(Group::Level2, 19, true, at)?;
    let first = signed(Group::Level1, 24, true, at)?;
    let last = signed(Group::Level2, 19, true, late - 12 * 3_600)?;

    let mut valid = Vec::new();
    for (case, level, epoch, valid_from) in [
        (
            case("alta con nivel 2", second.clone(), NOW, None),
            2,
            epoch,
            M0,
        ),
        (case("alta con nivel 1", first, NOW, None), 1, epoch, M0),
        (
            case(
                "a menos de 10 minutos de la hora fija",
                second.clone(),
                M0 - 599,
                None,
            ),
            2,
            epoch,
            M0 + 6 * 3_600,
        ),
        (
            case("alta en los 30 días finales", last.clone(), late, None),
            2,
            epoch,
            late + 6 * 3_600,
        ),
        (
            case(
                "renovación en los 30 días finales",
                last.clone(),
                late,
                Some(epoch),
            ),
            2,
            epoch + 1,
            late + 6 * 3_600,
        ),
        (
            case(
                "renovación justo antes de los 30 días",
                last.clone(),
                late - 7 * 3_600,
                Some(epoch),
            ),
            2,
            epoch,
            late - 6 * 3_600,
        ),
    ] {
        let confirmed = expected(&case.cut, level, epoch, valid_from)?;
        valid.push(case_json(&case, vec![("confirmed", confirmed)]));
    }

    let foreign = with(
        &cut_body(Group::Level2, 1, at, None, 0),
        "commitments",
        second
            .as_object()
            .and_then(|o| o.get("body"))
            .and_then(Json::as_object)
            .and_then(|b| b.get("commitments"))
            .cloned(),
    );
    let mut invalid = Vec::new();
    for (name, cut, error) in [
        (
            "un corte sin la firma de los testigos",
            cut(Group::Level2, 19, true, at)?,
            "E_WITNESS_QUORUM",
        ),
        (
            "un corte firmado por quien no es testigo",
            confirm(&cut(Group::Level2, 19, true, at)?, 1, &[WITNESS + 1]),
            "E_WITNESS_QUORUM",
        ),
        (
            "un corte con 19 compromisos",
            signed(Group::Level2, 18, true, at)?,
            "E_CUT_TOO_SMALL",
        ),
        (
            "el corte de quienes invitan",
            signed(Group::Inviters, 19, true, at)?,
            "E_CUT_GROUP",
        ),
        (
            "un corte de más de 24 horas",
            signed(Group::Level2, 19, true, at - 24 * 3_600)?,
            "E_CUT_STALE",
        ),
        (
            "un corte sin la persona",
            signed(Group::Level2, 20, false, at)?,
            "E_CRYPTO_NOT_A_MEMBER",
        ),
        (
            "un corte con otra raíz",
            confirm(&entry("cut", &foreign, &[]), 1, &[WITNESS]),
            "E_CRYPTO_PROOF",
        ),
    ] {
        let case = case(name, cut, NOW, None);
        invalid.push(case_json(&case, vec![("error", error.into())]));
    }

    let suite = obj(vec![
        ("suite", "membership".into()),
        ("wait", Json::Array(wait_vectors()?)),
        ("secret", hx(&PERSON)),
        (
            "phrase",
            String::from_utf8_lossy(phrase.expose()).into_owned().into(),
        ),
        ("commitment", hx(&identity.commitment())),
        ("witnesses", Json::Array(vec![hx(&pk(WITNESS))])),
        ("valid", Json::Array(valid)),
        ("invalid", Json::Array(invalid)),
    ]);
    Ok(suite.to_canonical_string() + "\n")
}

/// Quien se inscribió en [`NOW`] entra en el corte de [`M0`].
fn wait_vectors() -> Result<Vec<Json>, CoreError> {
    let level2 = |others, member, as_of| {
        Ok::<_, CoreError>(confirm(
            &cut(Group::Level2, others, member, as_of)?,
            1,
            &[WITNESS],
        ))
    };
    let hour = 3_600;
    let before = level2(3, false, M0 - 12 * hour)?;
    let (four, five) = (level2(6, true, M0)?, level2(7, true, M0)?);
    let other_group = confirm(&cut(Group::Level1, 7, true, M0)?, 1, &[WITNESS]);
    // Diez minutos antes de la hora fija anterior a la última que cabe en 24 horas.
    let until = M0 + 12 * hour - 600;
    let (soon, wait) = (M0 + 60, Some(("until", Json::Int(until))));
    let error = |code: &str| Some(("error", Json::from(code)));
    let cases = [
        (
            "cinco inscripciones nuevas",
            Some(&before),
            Some(&five),
            soon,
            None,
        ),
        (
            "cuatro inscripciones nuevas",
            Some(&before),
            Some(&four),
            soon,
            wait.clone(),
        ),
        (
            "el nodo dice que no había corte antes",
            None,
            Some(&level2(19, true, M0)?),
            soon,
            wait.clone(),
        ),
        (
            "el corte de antes tiene 12 horas",
            Some(&level2(3, false, M0 - 18 * hour)?),
            Some(&five),
            soon,
            None,
        ),
        (
            "el corte de antes es viejo",
            Some(&level2(3, false, M0 - 24 * hour)?),
            Some(&five),
            soon,
            wait.clone(),
        ),
        ("todavía no hay corte", None, None, soon, wait.clone()),
        (
            "un corte de antes de su hora fija",
            None,
            Some(&level2(19, false, M0 - 6 * hour)?),
            soon,
            wait.clone(),
        ),
        (
            "un segundo antes del límite",
            Some(&before),
            Some(&four),
            until - 1,
            wait,
        ),
        ("en el límite", Some(&before), Some(&four), until, None),
        (
            "un corte de otro grupo",
            Some(&before),
            Some(&other_group),
            soon,
            error("E_CUT_GROUP"),
        ),
        (
            "un corte sin la firma de los testigos",
            Some(&before),
            Some(&cut(Group::Level2, 7, true, M0)?),
            soon,
            error("E_WITNESS_QUORUM"),
        ),
    ];
    Ok(cases
        .into_iter()
        .map(|(name, before, cut, now, result)| {
            let mut pairs = vec![
                ("name", name.into()),
                ("enrolled", Json::Int(NOW)),
                ("now", Json::Int(now)),
            ];
            pairs.extend(before.map(|cut| ("before", cut.clone())));
            pairs.extend(cut.map(|cut| ("cut", cut.clone())));
            pairs.extend(result);
            obj(pairs)
        })
        .collect())
}

/// Una invitación de arranque para la persona de los vectores y su inscripción confirmada,
/// para probar la app sin un nodo de verdad. No sale igual dos veces: el código es al azar.
///
/// # Errors
/// Si el sistema no entrega aleatoriedad.
pub fn generate_guest() -> Result<String, CoreError> {
    let root = key(ROOT_INVITER);
    let from = [0x44; 32];
    let offer = offer_from_root(&root, NOW, Some(from)).map_err(internal)?;
    let invite = Invite::open(&offer.code, &offer.parcel).map_err(internal)?;
    let ctx = MemoryListContext {
        invite_root_key: pk(ROOT_INVITER),
        ..Default::default()
    };
    let sent = person()
        .enroll_entry(&ctx, &offer.code, &invite, NOW)
        .map_err(internal)?;
    let guest = obj(vec![
        ("now", Json::Int(NOW)),
        ("invite_root_key", hx(&pk(ROOT_INVITER))),
        ("from", hx(&from)),
        (
            "code",
            String::from_utf8_lossy(offer.code.to_text().expose())
                .into_owned()
                .into(),
        ),
        ("box", hx(&offer.code.box_id().map_err(internal)?)),
        ("parcel", hx(&offer.parcel)),
        ("confirmed", confirm(&Json::parse(&sent)?, 1, &[WITNESS])),
    ]);
    Ok(guest.to_canonical_string() + "\n")
}

pub(crate) fn run(suite: &BTreeMap<String, Json>, report: &mut SuiteReport) {
    let mut note = |name: &str, result: Result<(), String>| match result {
        Ok(()) => report.passed += 1,
        Err(e) => report.failures.push(format!("{name}: {e}")),
    };
    let (secret, ctx) = match setup(suite) {
        Ok(ready) => ready,
        Err(e) => return note("identidad", Err(e)),
    };
    note("identidad", Ok(()));
    for (list, check) in [
        (
            "valid",
            check_valid as fn(&AccountSecret, &MemoryListContext, &Json) -> _,
        ),
        ("invalid", check_invalid),
        ("wait", check_wait),
    ] {
        for vector in suite.get(list).and_then(Json::as_array).unwrap_or_default() {
            let name = vector
                .as_object()
                .and_then(|o| o.get("name"))
                .and_then(Json::as_str)
                .unwrap_or("sin nombre");
            note(name, check(&secret, &ctx, vector));
        }
    }
}

fn setup(suite: &BTreeMap<String, Json>) -> Result<(AccountSecret, MemoryListContext), String> {
    let text = |name: &str| suite.get(name).and_then(Json::as_str).unwrap_or_default();
    let secret = crate::decode_key(text("secret")).map_err(|e| e.to_string())?;
    let secret = AccountSecret::from_secret(SecretKey32::from_bytes(secret));
    if !secret.matches_phrase(text("phrase")) {
        return Err("frase distinta".into());
    }
    let identity = secret.membership().map_err(|e| e.to_string())?;
    if hex::encode(identity.commitment()) != text("commitment") {
        return Err("compromiso distinto".into());
    }
    let witnesses = suite
        .get("witnesses")
        .and_then(Json::as_array)
        .unwrap_or_default()
        .iter()
        .map(|w| crate::decode_key(w.as_str().unwrap_or_default()))
        .collect::<Result<_, _>>()
        .map_err(|e| e.to_string())?;
    let ctx = MemoryListContext {
        witness_sets: BTreeMap::from([(1, witnesses)]),
        ..Default::default()
    };
    Ok((secret, ctx))
}

fn make(
    secret: &AccountSecret,
    ctx: &MemoryListContext,
    vector: &Json,
) -> Result<Result<Vec<u8>, AccountError>, String> {
    let vector = vector.as_object().ok_or("no es un objeto")?;
    let cut = vector.get("cut").ok_or("falta cut")?.to_canonical_vec();
    let now = vector
        .get("now")
        .and_then(Json::as_int)
        .ok_or("falta now")?;
    let last_epoch = vector.get("last_epoch").and_then(Json::as_int);
    Ok(secret.account_entry(ctx, &cut, now, last_epoch))
}

fn check_valid(
    secret: &AccountSecret,
    ctx: &MemoryListContext,
    vector: &Json,
) -> Result<(), String> {
    let made = make(secret, ctx, vector)?.map_err(|e| e.to_string())?;
    let confirmed = vector
        .as_object()
        .and_then(|o| o.get("confirmed"))
        .ok_or("falta confirmed")?
        .to_canonical_vec();
    // Mismo `id`: mismo cuerpo, con sus plazos, su época y su código.
    check_confirmed_account(&made, &confirmed, ctx).map_err(|e| e.to_string())?;
    let entry = check_entry(&made, ctx).map_err(|e| e.to_string())?;
    if entry.proof().is_none() {
        return Err("sin prueba".into());
    }
    match check_confirmed_account(&made, &made, ctx) {
        Err(e) if e.code == ErrorCode::WitnessQuorum => Ok(()),
        other => Err(format!("una entrada sin confirmar dio {other:?}")),
    }
}

fn check_wait(_: &AccountSecret, ctx: &MemoryListContext, vector: &Json) -> Result<(), String> {
    let vector = vector.as_object().ok_or("no es un objeto")?;
    let cut = |name: &str| vector.get(name).map(Json::to_canonical_vec);
    let int = |name: &str| vector.get(name).and_then(Json::as_int);
    let waits = account_wait(
        ctx,
        cut("before").as_deref(),
        cut("cut").as_deref(),
        int("enrolled").ok_or("falta enrolled")?,
        int("now").ok_or("falta now")?,
    );
    let expected = vector.get("error").and_then(Json::as_str);
    match waits {
        Ok(until) if expected.is_none() && until == int("until") => Ok(()),
        Err(e) if Some(e.code.as_str()) == expected => Ok(()),
        other => Err(format!("dio {other:?}")),
    }
}

fn check_invalid(
    secret: &AccountSecret,
    ctx: &MemoryListContext,
    vector: &Json,
) -> Result<(), String> {
    let expected = vector
        .as_object()
        .and_then(|o| o.get("error"))
        .and_then(Json::as_str)
        .unwrap_or_default();
    match make(secret, ctx, vector)? {
        Err(e) if e.to_string().split(':').next() == Some(expected) => Ok(()),
        Err(e) => Err(format!("se esperaba {expected} y dio {e}")),
        Ok(_) => Err("se aceptó".into()),
    }
}
