//! Vectores dorados de la lista de verificación (`spec/vectors/list.json`, `docs/06` §11).
//!
//! - `valid` e `invalid`: entradas sueltas, con el contexto (llave de arranque y conjuntos
//!   de testigos) incluido en el archivo.
//! - `rules`: reglas entre entradas o con reloj, con todos sus datos.
//!
//! Las pruebas de pertenencia son bytes de relleno: aquí se comprueba la forma, no la
//! prueba, que tiene las suyas en `social-crypto` y `services/registry`. Llaves y compromisos son sintéticos.

use std::collections::BTreeMap;

use social_crypto::{SecretKey32, SigningKey, sha256};

use crate::hexfmt::decode_fixed;
use crate::kinds::{DAY, ROTATE_DELAY};
use crate::list::{
    ACCOUNT_VALIDITY, AccountRecord, Body, Cut, EPOCH, Group, INVITE_PERIOD, INVITE_VALIDITY,
    LEVEL_VALIDITY, ListContext, MARK, MAX_ENTRY_BYTES, RotationRecord, check_account_cut,
    check_cancel, check_cut_successor, check_entry, check_invite_cut, check_reception,
    check_witness_set_replacement, confirmed_digest, invite_grant_digest, invite_root_code,
    level_at, witness_message,
};
use crate::vectors::SuiteReport;
use crate::{AccountError, AccountSecret, CoreError, ErrorCode, Json, UnsignedEvent};

/// Hora fija de referencia de los vectores.
pub(crate) const M0: i64 = 82_871 * MARK;
/// Llegada de una entrada que vale desde `M0`.
pub(crate) const NOW: i64 = M0 - 3_600;
/// `created_at` de los cambios de llave.
const ROTATED_AT: i64 = M0 - 300;

const INVITE: u8 = 1;
pub(crate) const ROOT_INVITER: u8 = 2;
const ACCOUNT: u8 = 3;
const NEW_ACCOUNT: u8 = 4;
const STRANGER: u8 = 5;
const EMERGENCY: u8 = 6;
const WITNESSES: [u8; 5] = [10, 11, 12, 13, 14];

/// Contexto en memoria para comprobar entradas.
#[derive(Debug, Default, Clone)]
pub struct MemoryListContext {
    /// Llave pública de arranque.
    pub invite_root_key: [u8; 32],
    /// Llave pública de emergencia.
    pub emergency_key: [u8; 32],
    /// Conjuntos de testigos por número.
    pub witness_sets: BTreeMap<i64, Vec<[u8; 32]>>,
}

impl ListContext for MemoryListContext {
    fn invite_root_key(&self) -> [u8; 32] {
        self.invite_root_key
    }
    fn emergency_key(&self) -> [u8; 32] {
        self.emergency_key
    }
    fn witness_set(&self, number: i64) -> Option<Vec<[u8; 32]>> {
        self.witness_sets.get(&number).cloned()
    }
}

pub(crate) fn key(n: u8) -> SigningKey {
    let mut seed = [0u8; 32];
    seed[0] = n;
    seed[31] = 0x3e;
    SigningKey::from_seed(&SecretKey32::from_bytes(seed))
}

pub(crate) fn pk(n: u8) -> [u8; 32] {
    key(n).verifying_key().to_bytes()
}

pub(crate) fn hx(bytes: &[u8]) -> Json {
    hex::encode(bytes).into()
}

fn pkh(n: u8) -> Json {
    hx(&pk(n))
}

/// Elemento sintético del campo: un hash con el primer byte recortado.
fn element(label: &str) -> [u8; 32] {
    let mut e = sha256(label.as_bytes());
    e[0] &= 0x0f;
    e
}

pub(crate) fn commitments(n: usize) -> Vec<[u8; 32]> {
    let mut list: Vec<_> = (0..n)
        .map(|i| element(&format!("compromiso {i}")))
        .collect();
    list.sort_unstable();
    list
}

pub(crate) fn obj(pairs: Vec<(&str, Json)>) -> Json {
    Json::Object(pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

/// Copia de un objeto con un campo cambiado, o quitado si `value` es `None`.
pub(crate) fn with(base: &Json, name: &str, value: Option<Json>) -> Json {
    let mut map = base.as_object().cloned().unwrap_or_default();
    match value {
        Some(v) => map.insert(name.to_owned(), v),
        None => map.remove(name),
    };
    Json::Object(map)
}

fn entry_id(class: &str, body: &Json) -> [u8; 32] {
    sha256(
        &Json::Array(vec!["social/list/v1".into(), class.into(), body.clone()]).to_canonical_vec(),
    )
}

/// Entrada con las firmas dadas, cada una como (llave, mensaje); `None` firma `id`.
pub(crate) fn entry(class: &str, body: &Json, signers: &[(u8, Option<[u8; 32]>)]) -> Json {
    let id = entry_id(class, body);
    let sigs = signers
        .iter()
        .map(|(n, message)| hx(&key(*n).sign(&message.unwrap_or(id)).to_bytes()))
        .collect();
    obj(vec![
        ("v", Json::Int(1)),
        ("id", hx(&id)),
        ("class", class.into()),
        ("body", body.clone()),
        ("sigs", Json::Array(sigs)),
    ])
}

pub(crate) fn confirm(entry: &Json, set: i64, witnesses: &[u8]) -> Json {
    let id = entry
        .as_object()
        .and_then(|o| o.get("id"))
        .and_then(Json::as_str)
        .and_then(|s| decode_fixed::<32>(s, "id").ok())
        .unwrap_or_default();
    let message = witness_message(set, &id);
    let mut signatures: Vec<_> = witnesses
        .iter()
        .map(|w| (pk(*w), key(*w).sign(&message).to_bytes()))
        .collect();
    signatures.sort_unstable();
    confirmation(entry, set, &signatures)
}

fn confirmation(entry: &Json, set: i64, signatures: &[([u8; 32], [u8; 64])]) -> Json {
    let signatures = signatures
        .iter()
        .map(|(w, s)| Json::Array(vec![hx(w), hx(s)]))
        .collect();
    with(
        entry,
        "confirmation",
        Some(obj(vec![
            ("set", Json::Int(set)),
            ("signatures", Json::Array(signatures)),
        ])),
    )
}

fn invite_root_body() -> Json {
    obj(vec![
        ("invite_key", pkh(INVITE)),
        ("invite_expires_at", Json::Int(M0 + DAY)),
        ("code", hx(&invite_root_code(&pk(INVITE)))),
        ("commitment", hx(&element("compromiso 0"))),
        ("valid_from", Json::Int(M0)),
    ])
}

fn invite_root_entry(body: &Json) -> Json {
    let expires_at = body
        .as_object()
        .and_then(|o| o.get("invite_expires_at"))
        .and_then(Json::as_int)
        .unwrap_or_default();
    let grant = invite_grant_digest(&pk(INVITE), expires_at);
    entry(
        "enroll.invite_root",
        body,
        &[(INVITE, None), (ROOT_INVITER, Some(grant))],
    )
}

fn invite_body() -> Json {
    obj(vec![
        ("proof_system", Json::Int(1)),
        ("invite_key", pkh(INVITE)),
        ("invite_expires_at", Json::Int(M0 + DAY)),
        ("period", Json::Int(M0 / INVITE_PERIOD)),
        ("slot", Json::Int(3)),
        ("cut", hx(&sha256(b"corte"))),
        ("code", hx(&element("casilla"))),
        ("commitment", hx(&element("compromiso 1"))),
        ("valid_from", Json::Int(M0)),
    ])
}

pub(crate) fn account_body(level: i64, epoch: i64, valid_from: i64) -> Json {
    let valid_until = (valid_from + ACCOUNT_VALIDITY).min((epoch + 1) * EPOCH);
    let body = obj(vec![
        ("proof_system", Json::Int(1)),
        ("account", pkh(ACCOUNT)),
        ("level", Json::Int(level)),
        ("epoch", Json::Int(epoch)),
        ("valid_from", Json::Int(valid_from)),
        ("valid_until", Json::Int(valid_until)),
        ("cut", hx(&sha256(b"corte"))),
        ("code", hx(&element(&format!("cuenta {epoch}")))),
    ]);
    if level == 1 {
        return body;
    }
    let until = (valid_from + LEVEL_VALIDITY).min(valid_until);
    with(&body, "level_until", Some(Json::Int(until)))
}

pub(crate) fn cut_body(
    group: Group,
    number: i64,
    as_of: i64,
    prev: Option<[u8; 32]>,
    n: usize,
) -> Json {
    let list = commitments(n).iter().map(|c| hx(c)).collect();
    let body = obj(vec![
        ("group", group.as_str().into()),
        ("number", Json::Int(number)),
        ("as_of", Json::Int(as_of)),
        ("root", hx(&element("raíz"))),
        ("commitments", Json::Array(list)),
    ]);
    match prev {
        Some(id) => with(&body, "prev", Some(hx(&id))),
        None => body,
    }
}

fn rotate_event(signer: u8, new_account: Json, effective_at: i64) -> Json {
    let content = [
        ("new_account".to_owned(), new_account),
        ("effective_at".to_owned(), Json::Int(effective_at)),
    ];
    UnsignedEvent {
        account: pk(ACCOUNT),
        signer: pk(signer),
        created_at: ROTATED_AT,
        kind: "account.rotate".into(),
        tags: vec![],
        content: content.into_iter().collect(),
    }
    .sign_unchecked(&key(signer))
    .to_json()
}

fn rotate_body(effective_at: i64) -> Json {
    obj(vec![(
        "event",
        rotate_event(ACCOUNT, pkh(NEW_ACCOUNT), effective_at),
    )])
}

fn witness_set_body() -> Json {
    let mut keys: Vec<_> = WITNESSES[1..].iter().map(|n| pk(*n)).collect();
    keys.sort_unstable();
    obj(vec![
        ("number", Json::Int(2)),
        (
            "witnesses",
            Json::Array(keys.iter().map(|k| hx(k)).collect()),
        ),
        ("confirmed_count", Json::Int(2)),
        (
            "confirmed_digest",
            hx(&confirmed_digest(&[sha256(b"b"), sha256(b"a")])),
        ),
    ])
}

/// Cambio de testigos de emergencia, firmado por la llave dada.
fn emergency_entry(number: i64, witness: u8, signer: u8) -> Json {
    let body = with(&witness_set_body(), "number", Some(Json::Int(number)));
    let body = with(&body, "witnesses", Some(Json::Array(vec![pkh(witness)])));
    entry("witness_set.emergency", &body, &[(signer, None)])
}

/// Contexto de los vectores. Conjunto 1: un testigo. Conjunto 2: cuatro.
#[must_use]
pub fn vector_context() -> MemoryListContext {
    let set = |list: &[u8]| {
        let mut keys: Vec<_> = list.iter().map(|n| pk(*n)).collect();
        keys.sort_unstable();
        keys
    };
    MemoryListContext {
        invite_root_key: pk(ROOT_INVITER),
        emergency_key: pk(EMERGENCY),
        witness_sets: [(1, set(&WITNESSES[..1])), (2, set(&WITNESSES[1..]))]
            .into_iter()
            .collect(),
    }
}

/// Cuenta de prueba en la lista: la entrada de `secret`, sin la prueba de pertenencia y con la
/// firma del testigo inventado del conjunto 1 de [`vector_context`]. `valid_from` es una hora
/// fija. Nadie fuera de las pruebas confía en ese testigo.
///
/// # Errors
/// Los de la firma. Una hora que no es fija da una entrada que no se admite.
pub fn test_listing(
    secret: &AccountSecret,
    level: i64,
    valid_from: i64,
) -> Result<Vec<u8>, AccountError> {
    let body = account_body(level, valid_from.div_euclid(EPOCH), valid_from);
    let body = with(&body, "account", Some(hx(&secret.account()?)));
    let signature = secret.sign_entry(&entry_id("account", &body))?;
    let entry = with(
        &entry("account", &body, &[]),
        "sigs",
        Some(Json::Array(vec![hx(&signature)])),
    );
    Ok(confirm(&entry, 1, &WITNESSES[..1]).to_canonical_vec())
}

fn context_json(ctx: &MemoryListContext) -> Json {
    let sets = ctx
        .witness_sets
        .iter()
        .map(|(n, keys)| {
            obj(vec![
                ("number", Json::Int(*n)),
                (
                    "witnesses",
                    Json::Array(keys.iter().map(|k| hx(k)).collect()),
                ),
            ])
        })
        .collect();
    obj(vec![
        ("invite_root_key", hx(&ctx.invite_root_key)),
        ("emergency_key", hx(&ctx.emergency_key)),
        ("witness_sets", Json::Array(sets)),
    ])
}

fn load_context(value: &Json) -> Option<MemoryListContext> {
    let o = value.as_object()?;
    let bytes = |v: &Json| decode_fixed::<32>(v.as_str()?, "context").ok();
    let mut ctx = MemoryListContext {
        invite_root_key: bytes(o.get("invite_root_key")?)?,
        emergency_key: bytes(o.get("emergency_key")?)?,
        witness_sets: BTreeMap::new(),
    };
    for set in o.get("witness_sets")?.as_array()? {
        let set = set.as_object()?;
        let keys = set.get("witnesses")?.as_array()?;
        ctx.witness_sets.insert(
            set.get("number")?.as_int()?,
            keys.iter().map(bytes).collect::<Option<_>>()?,
        );
    }
    Some(ctx)
}

fn account_entry(body: &Json) -> Json {
    entry("account", body, &[(ACCOUNT, None)])
}

fn valid_cases() -> Vec<(&'static str, Json)> {
    let epoch = M0 / EPOCH;
    let end = (epoch + 1) * EPOCH;
    let with_proof = |e: Json| with(&e, "proof", Some("00ff".into()));
    let level2 = account_entry(&account_body(2, epoch, M0));
    vec![
        (
            "inscripción con invitación de arranque",
            invite_root_entry(&invite_root_body()),
        ),
        (
            "inscripción con invitación anónima y prueba",
            with_proof(entry("enroll.invite", &invite_body(), &[(INVITE, None)])),
        ),
        (
            "corte número 1",
            entry("cut", &cut_body(Group::Level1, 1, M0, None, 20), &[]),
        ),
        (
            "corte vacío número 2",
            entry(
                "cut",
                &cut_body(Group::Inviters, 2, M0, Some(sha256(b"corte")), 0),
                &[],
            ),
        ),
        ("cuenta de nivel 2 con prueba", with_proof(level2.clone())),
        (
            "cuenta de nivel 1",
            account_entry(&account_body(1, epoch, M0)),
        ),
        (
            "renovación con plazos recortados por el fin de la época",
            account_entry(&account_body(3, epoch, end - MARK)),
        ),
        (
            "código de la época siguiente en los 30 días finales",
            account_entry(&account_body(2, epoch + 1, end - 30 * DAY)),
        ),
        (
            "cambio de llave",
            entry(
                "rotate",
                &rotate_body(M0 + ROTATE_DELAY),
                &[(NEW_ACCOUNT, None)],
            ),
        ),
        (
            "cancelación de un cambio de llave",
            entry(
                "rotate.cancel",
                &obj(vec![
                    ("account", pkh(ACCOUNT)),
                    ("rotate", hx(&sha256(b"cambio"))),
                    ("at", Json::Int(M0)),
                ]),
                &[(ACCOUNT, None)],
            ),
        ),
        (
            "confirmada por el único testigo",
            confirm(&level2, 1, &WITNESSES[..1]),
        ),
        (
            "confirmada por tres de cuatro testigos",
            confirm(&level2, 2, &WITNESSES[1..4]),
        ),
        (
            "cambio de testigos confirmado por el conjunto anterior",
            confirm(
                &entry("witness_set", &witness_set_body(), &[]),
                1,
                &WITNESSES[..1],
            ),
        ),
        (
            "cambio de testigos con la llave de emergencia",
            emergency_entry(2, NEW_ACCOUNT, EMERGENCY),
        ),
    ]
}

fn invalid_cases() -> Vec<(&'static str, String, ErrorCode)> {
    let epoch = M0 / EPOCH;
    let end = (epoch + 1) * EPOCH;
    let account = account_body(2, epoch, M0);
    let good = account_entry(&account);
    let text = good.to_canonical_string();
    let invite = |body: &Json| entry("enroll.invite", body, &[(INVITE, None)]);
    let cut = cut_body(Group::Level1, 1, M0, None, 3);
    let list = commitments(3);
    let unsorted = Json::Array(vec![hx(&list[1]), hx(&list[0])]);
    let repeated = Json::Array(vec![hx(&list[0]), hx(&list[0])]);
    let order = "30644e72e131a029b85045b68181585d2833e84879b9709143e1f593f0000001";
    let id = entry_id("account", &account);
    let sign = |n: u8, set: i64| (pk(n), key(n).sign(&witness_message(set, &id)).to_bytes());
    let mut disordered = [sign(11, 2), sign(12, 2), sign(13, 2)];
    disordered.sort_unstable();
    disordered.reverse();
    let mut small_order = [0u8; 32];
    small_order[0] = 1;

    let entries: Vec<(&'static str, Json, ErrorCode)> = vec![
        (
            "campo extra en la entrada",
            with(&good, "extra", Some(Json::Bool(true))),
            ErrorCode::UnknownField,
        ),
        (
            "versión 2",
            with(&good, "v", Some(Json::Int(2))),
            ErrorCode::VersionUnsupported,
        ),
        (
            "clase desconocida",
            entry("enroll.otra", &account, &[(ACCOUNT, None)]),
            ErrorCode::Schema,
        ),
        (
            "falta el cuerpo",
            with(&good, "body", None),
            ErrorCode::Schema,
        ),
        (
            "campo extra en el cuerpo",
            account_entry(&with(&account, "method", Some("invite".into()))),
            ErrorCode::UnknownField,
        ),
        (
            "falta un campo del cuerpo",
            account_entry(&with(&account, "code", None)),
            ErrorCode::Schema,
        ),
        (
            "prueba en una clase que no la lleva",
            with(&entry("cut", &cut, &[]), "proof", Some("00".into())),
            ErrorCode::UnknownField,
        ),
        (
            "prueba en mayúsculas",
            with(&good, "proof", Some("00FF".into())),
            ErrorCode::Schema,
        ),
        (
            "sistema de pruebas desconocido",
            account_entry(&with(&account, "proof_system", Some(Json::Int(2)))),
            ErrorCode::Schema,
        ),
        (
            "nivel 4",
            account_entry(&with(&account, "level", Some(Json::Int(4)))),
            ErrorCode::Schema,
        ),
        (
            "código igual al orden del campo",
            account_entry(&with(&account, "code", Some(order.into()))),
            ErrorCode::Schema,
        ),
        (
            "compromiso cero",
            invite(&with(&invite_body(), "commitment", Some(hx(&[0; 32])))),
            ErrorCode::Schema,
        ),
        (
            "llave de cuenta de orden pequeño",
            account_entry(&with(&account, "account", Some(hx(&small_order)))),
            ErrorCode::PublicKeyInvalid,
        ),
        (
            "valid_from fuera de una hora fija",
            account_entry(&with(&account, "valid_from", Some(Json::Int(M0 + 1)))),
            ErrorCode::Schema,
        ),
        (
            "valid_until elegido por el cliente",
            account_entry(&with(
                &account,
                "valid_until",
                Some(Json::Int(M0 + 50 * DAY)),
            )),
            ErrorCode::EntryWindow,
        ),
        (
            "nivel 2 de más de 10 días",
            account_entry(&with(
                &account,
                "level_until",
                Some(Json::Int(M0 + 11 * DAY)),
            )),
            ErrorCode::EntryWindow,
        ),
        (
            "nivel 1 con level_until",
            account_entry(&with(&account, "level", Some(Json::Int(1)))),
            ErrorCode::EntryWindow,
        ),
        (
            "código de la época siguiente antes de los 30 días finales",
            account_entry(&account_body(2, epoch + 1, end - 30 * DAY - MARK)),
            ErrorCode::EntryWindow,
        ),
        (
            "código de una época terminada",
            account_entry(&account_body(2, epoch, end)),
            ErrorCode::EntryWindow,
        ),
        (
            "contenido alterado después de firmar",
            with(&good, "body", Some(account_body(3, epoch, M0))),
            ErrorCode::IdMismatch,
        ),
        (
            "cuenta firmada por otra llave",
            entry("account", &account, &[(STRANGER, None)]),
            ErrorCode::SigInvalid,
        ),
        (
            "cuenta sin firma",
            with(&good, "sigs", Some(Json::Array(vec![]))),
            ErrorCode::Schema,
        ),
        (
            "invitación de arranque firmada por otra llave",
            entry(
                "enroll.invite_root",
                &invite_root_body(),
                &[
                    (INVITE, None),
                    (STRANGER, Some(invite_grant_digest(&pk(INVITE), M0 + DAY))),
                ],
            ),
            ErrorCode::SigInvalid,
        ),
        (
            "invitación de arranque con otro código",
            invite_root_entry(&with(
                &invite_root_body(),
                "code",
                Some(hx(&sha256(b"otro"))),
            )),
            ErrorCode::Schema,
        ),
        (
            "invitación de arranque ya vencida",
            invite_root_entry(&with(
                &invite_root_body(),
                "invite_expires_at",
                Some(Json::Int(M0 - 2 * MARK - 1)),
            )),
            ErrorCode::EntryWindow,
        ),
        (
            "casilla 10",
            invite(&with(&invite_body(), "slot", Some(Json::Int(10)))),
            ErrorCode::Schema,
        ),
        (
            "invitación con un vencimiento que no es de su periodo",
            invite(&with(
                &invite_body(),
                "invite_expires_at",
                Some(Json::Int(
                    (M0 / INVITE_PERIOD + 1) * INVITE_PERIOD + 8 * DAY,
                )),
            )),
            ErrorCode::EntryWindow,
        ),
        (
            "invitación de un periodo que no ha empezado",
            invite(&with(
                &with(
                    &invite_body(),
                    "period",
                    Some(Json::Int(M0 / INVITE_PERIOD + 1)),
                ),
                "invite_expires_at",
                Some(Json::Int((M0 / INVITE_PERIOD + 1) * INVITE_PERIOD + DAY)),
            )),
            ErrorCode::EntryWindow,
        ),
        (
            "corte sin ordenar",
            entry("cut", &with(&cut, "commitments", Some(unsorted)), &[]),
            ErrorCode::Schema,
        ),
        (
            "corte con un compromiso repetido",
            entry("cut", &with(&cut, "commitments", Some(repeated)), &[]),
            ErrorCode::Schema,
        ),
        (
            "corte de un grupo desconocido",
            entry("cut", &with(&cut, "group", Some("level4".into())), &[]),
            ErrorCode::Schema,
        ),
        (
            "corte número 2 sin el anterior",
            entry("cut", &with(&cut, "number", Some(Json::Int(2))), &[]),
            ErrorCode::Schema,
        ),
        (
            "cambio de llave con menos de 72 horas",
            entry(
                "rotate",
                &rotate_body(M0 - MARK + ROTATE_DELAY),
                &[(NEW_ACCOUNT, None)],
            ),
            ErrorCode::LimitExceeded,
        ),
        (
            "cambio de llave fuera de una hora fija",
            entry(
                "rotate",
                &rotate_body(M0 + ROTATE_DELAY + 1),
                &[(NEW_ACCOUNT, None)],
            ),
            ErrorCode::Schema,
        ),
        (
            "cancelación sin hora",
            entry(
                "rotate.cancel",
                &obj(vec![
                    ("account", pkh(ACCOUNT)),
                    ("rotate", hx(&sha256(b"cambio"))),
                ]),
                &[(ACCOUNT, None)],
            ),
            ErrorCode::Schema,
        ),
        (
            "cambio de llave a la misma llave",
            entry(
                "rotate",
                &obj(vec![(
                    "event",
                    rotate_event(ACCOUNT, pkh(ACCOUNT), M0 + ROTATE_DELAY),
                )]),
                &[(ACCOUNT, None)],
            ),
            ErrorCode::Schema,
        ),
        (
            "cambio de llave firmado por otra llave",
            entry(
                "rotate",
                &obj(vec![(
                    "event",
                    rotate_event(STRANGER, pkh(NEW_ACCOUNT), M0 + ROTATE_DELAY),
                )]),
                &[(NEW_ACCOUNT, None)],
            ),
            ErrorCode::SignerRole,
        ),
        (
            "cambio de llave sin la firma de la llave nueva",
            entry(
                "rotate",
                &rotate_body(M0 + ROTATE_DELAY),
                &[(ACCOUNT, None)],
            ),
            ErrorCode::SigInvalid,
        ),
        (
            "conjunto de testigos vacío",
            entry(
                "witness_set",
                &with(&witness_set_body(), "witnesses", Some(Json::Array(vec![]))),
                &[],
            ),
            ErrorCode::Schema,
        ),
        (
            "cambio de testigos confirmado por el conjunto nuevo",
            confirm(
                &entry("witness_set", &witness_set_body(), &[]),
                2,
                &WITNESSES[1..],
            ),
            ErrorCode::WitnessSetUnknown,
        ),
        (
            "cambio de emergencia firmado por el testigo",
            emergency_entry(2, NEW_ACCOUNT, WITNESSES[0]),
            ErrorCode::SigInvalid,
        ),
        (
            "cambio de emergencia presentado como normal",
            with(
                &emergency_entry(2, NEW_ACCOUNT, EMERGENCY),
                "class",
                Some("witness_set".into()),
            ),
            ErrorCode::Schema,
        ),
        (
            "cambio de emergencia con confirmación",
            confirm(
                &emergency_entry(2, NEW_ACCOUNT, EMERGENCY),
                1,
                &WITNESSES[..1],
            ),
            ErrorCode::UnknownField,
        ),
        (
            "cambio de emergencia cuando ya hubo cuatro testigos",
            emergency_entry(3, NEW_ACCOUNT, EMERGENCY),
            ErrorCode::WitnessSetSuccessor,
        ),
        (
            "cambio de emergencia que se salta un número",
            emergency_entry(4, NEW_ACCOUNT, EMERGENCY),
            ErrorCode::WitnessSetUnknown,
        ),
        (
            "la llave de emergencia no confirma entradas",
            confirm(&good, 1, &[EMERGENCY]),
            ErrorCode::WitnessQuorum,
        ),
        (
            "conjunto de testigos desconocido",
            confirm(&good, 3, &WITNESSES[..1]),
            ErrorCode::WitnessSetUnknown,
        ),
        (
            "dos de cuatro testigos",
            confirm(&good, 2, &WITNESSES[1..3]),
            ErrorCode::WitnessQuorum,
        ),
        (
            "firma de quien no es testigo",
            confirm(&good, 1, &[STRANGER]),
            ErrorCode::WitnessQuorum,
        ),
        (
            "firma de testigo hecha para otro conjunto",
            confirmation(&good, 1, &[sign(WITNESSES[0], 2)]),
            ErrorCode::SigInvalid,
        ),
        (
            "el mismo testigo dos veces",
            confirmation(&good, 2, &[sign(11, 2), sign(11, 2), sign(11, 2)]),
            ErrorCode::Schema,
        ),
        (
            "testigos sin ordenar",
            confirmation(&good, 2, &disordered),
            ErrorCode::Schema,
        ),
        (
            "confirmación sin firmas",
            confirmation(&good, 1, &[]),
            ErrorCode::Schema,
        ),
    ];
    let mut out: Vec<_> = entries
        .into_iter()
        .map(|(name, e, code)| (name, e.to_canonical_string(), code))
        .collect();
    out.push((
        "espacio de más",
        text.replacen(',', ", ", 1),
        ErrorCode::JsonNotCanonical,
    ));
    out.push(("no es JSON", "{".into(), ErrorCode::JsonInvalid));
    out
}

struct Rule {
    name: &'static str,
    rule: &'static str,
    input: Json,
    /// Código esperado, o `None` si se acepta.
    error: Option<ErrorCode>,
    /// Nivel esperado en las reglas `level` (0 si no tiene).
    level: Option<i64>,
}

fn cancel_entry(account: u8, rotate: &[u8; 32], at: i64) -> Json {
    let body = obj(vec![
        ("account", pkh(account)),
        ("rotate", hx(rotate)),
        ("at", Json::Int(at)),
    ]);
    entry("rotate.cancel", &body, &[(account, None)])
}

fn cancel_rules() -> Vec<Rule> {
    let effective_at = M0 + ROTATE_DELAY;
    let body = rotate_body(effective_at);
    let id = entry_id("rotate", &body);
    let rotate = entry("rotate", &body, &[(NEW_ACCOUNT, None)]);
    [
        (
            "cancelación en la última hora fija antes del cambio",
            cancel_entry(ACCOUNT, &id, effective_at - MARK),
            None,
        ),
        (
            "cancelación cuando el cambio ya surtió efecto",
            cancel_entry(ACCOUNT, &id, effective_at),
            Some(ErrorCode::EntryWindow),
        ),
        (
            "cancelación de otra rotación",
            cancel_entry(ACCOUNT, &sha256(b"otra"), M0),
            Some(ErrorCode::Schema),
        ),
        (
            "cancelación firmada por otra cuenta",
            cancel_entry(STRANGER, &id, M0),
            Some(ErrorCode::Schema),
        ),
    ]
    .into_iter()
    .map(|(name, cancel, error)| Rule {
        name,
        rule: "cancel",
        input: obj(vec![
            ("rotate", rotate.to_canonical_string().into()),
            ("cancel", cancel.to_canonical_string().into()),
        ]),
        error,
        level: None,
    })
    .collect()
}

fn witness_set_rules() -> Vec<Rule> {
    let normal = confirm(
        &entry("witness_set", &witness_set_body(), &[]),
        1,
        &WITNESSES[..1],
    );
    let id = |e: &Json| {
        e.as_object()
            .and_then(|o| o.get("id"))
            .and_then(Json::as_str)
            .map(str::to_owned)
    };
    let mut emergency = [
        emergency_entry(2, NEW_ACCOUNT, EMERGENCY),
        emergency_entry(2, STRANGER, EMERGENCY),
    ];
    emergency.sort_by_key(id);
    let [low, high] = &emergency;
    let kept = Some(ErrorCode::WitnessSetSuccessor);
    [
        (
            "el de emergencia sustituye a uno normal de cuatro testigos",
            &normal,
            high,
            None,
        ),
        (
            "el normal no sustituye al de emergencia",
            high,
            &normal,
            kept,
        ),
        ("entre dos de emergencia, gana el id menor", high, low, None),
        (
            "entre dos de emergencia, el id mayor no entra",
            low,
            high,
            kept,
        ),
        (
            "un cambio de testigos repetido no sustituye",
            low,
            low,
            kept,
        ),
    ]
    .into_iter()
    .map(|(name, current, candidate, error)| Rule {
        name,
        rule: "witness_set_replacement",
        input: obj(vec![
            ("current", current.to_canonical_string().into()),
            ("candidate", candidate.to_canonical_string().into()),
        ]),
        error,
        level: None,
    })
    .collect()
}

fn reception_rules() -> Vec<Rule> {
    let epoch = M0 / EPOCH;
    let account = account_entry(&account_body(2, epoch, M0));
    let invite = invite_root_entry(&invite_root_body());
    let cut = entry("cut", &cut_body(Group::Level1, 1, M0, None, 20), &[]);
    let rotate = |effective_at| entry("rotate", &rotate_body(effective_at), &[(NEW_ACCOUNT, None)]);
    let cancel = cancel_entry(ACCOUNT, &sha256(b"cambio"), M0);
    let late = Some(ErrorCode::EntryWindow);
    [
        ("llega antes de su hora fija", &account, NOW, None),
        ("llega una hora fija antes", &account, NOW - MARK, None),
        (
            "llega dos horas fijas antes",
            &account,
            NOW - 2 * MARK,
            late,
        ),
        ("llega justo en su hora fija", &account, M0, late),
        ("invitación vencida al llegar", &invite, M0 + DAY, late),
        ("corte de la última hora fija", &cut, M0 + 60, None),
        ("corte de una hora fija anterior", &cut, M0 + MARK, late),
        ("corte adelantado", &cut, NOW, late),
        (
            "cambio de llave con 72 horas desde la llegada",
            &rotate(M0 + ROTATE_DELAY),
            M0,
            None,
        ),
        (
            "cambio de llave que llega tarde y deja menos de 72 horas",
            &rotate(M0 + ROTATE_DELAY),
            M0 + 1,
            late,
        ),
        (
            "cambio de llave con fecha antigua",
            &rotate(M0 + ROTATE_DELAY + MARK),
            ROTATED_AT + 601,
            late,
        ),
        (
            "cambio de llave demasiado lejano",
            &rotate(M0 + ROTATE_DELAY + DAY),
            M0 - 1,
            late,
        ),
        ("cancelación de la última hora fija", &cancel, M0 + 60, None),
        ("cancelación con hora antigua", &cancel, M0 + MARK, late),
        ("cancelación con hora adelantada", &cancel, M0 - 1, late),
    ]
    .into_iter()
    .map(|(name, e, now, error)| Rule {
        name,
        rule: "reception",
        input: obj(vec![
            ("entry", e.to_canonical_string().into()),
            ("now", Json::Int(now)),
        ]),
        error,
        level: None,
    })
    .collect()
}

fn cut_rules() -> Vec<Rule> {
    let all = commitments(22);
    let hex_list = |list: &[[u8; 32]]| Json::Array(list.iter().map(|c| hx(c)).collect());
    let prev_body = with(
        &cut_body(Group::Level1, 1, M0, None, 0),
        "commitments",
        Some(hex_list(&all[..21])),
    );
    let prev = entry("cut", &prev_body, &[]);
    let prev_id = entry_id("cut", &prev_body);
    let next = |list: &[[u8; 32]]| {
        with(
            &cut_body(Group::Level1, 2, M0 + MARK, Some(prev_id), 0),
            "commitments",
            Some(hex_list(list)),
        )
    };
    let broken = Some(ErrorCode::CutContinuity);
    let mut rules: Vec<Rule> = [
        ("añade un compromiso", next(&all), &all[..], None),
        ("sale uno vencido", next(&all[1..]), &all[1..], None),
        ("falta uno vigente", next(&all[1..]), &all[..], broken),
        (
            "incluye uno sin inscripción",
            next(&all),
            &all[..21],
            broken,
        ),
        (
            "se salta un número",
            with(&next(&all), "number", Some(Json::Int(3))),
            &all[..],
            broken,
        ),
        (
            "cita otro corte anterior",
            with(&next(&all), "prev", Some(hx(&sha256(b"otro")))),
            &all[..],
            broken,
        ),
        (
            "no avanza la hora",
            with(&next(&all), "as_of", Some(Json::Int(M0))),
            &all[..],
            broken,
        ),
        (
            "cambia de grupo",
            with(&next(&all), "group", Some("level2".into())),
            &all[..],
            broken,
        ),
    ]
    .into_iter()
    .map(|(name, body, current, error)| Rule {
        name,
        rule: "cut_successor",
        input: obj(vec![
            ("prev", prev.to_canonical_string().into()),
            (
                "next",
                entry("cut", &body, &[]).to_canonical_string().into(),
            ),
            ("current", hex_list(current)),
        ]),
        error,
        level: None,
    })
    .collect();

    let cut = |n: usize| entry("cut", &cut_body(Group::Level2, 1, M0, None, n), &[]);
    let uses = [
        ("20 compromisos", 20, "level2", false, M0 + DAY, None),
        (
            "19 compromisos",
            19,
            "level2",
            true,
            M0,
            Some(ErrorCode::CutTooSmall),
        ),
        (
            "corte de otro grupo",
            20,
            "level3",
            true,
            M0,
            Some(ErrorCode::CutGroup),
        ),
        (
            "corte de más de 24 horas",
            20,
            "level2",
            false,
            M0 + DAY + 1,
            Some(ErrorCode::CutStale),
        ),
        (
            "corte antiguo que sigue siendo el último",
            20,
            "level2",
            true,
            M0 + 30 * DAY,
            None,
        ),
    ];
    rules.extend(
        uses.into_iter()
            .map(|(name, n, group, latest, now, error)| Rule {
                name,
                rule: "account_cut",
                input: obj(vec![
                    ("cut", cut(n).to_canonical_string().into()),
                    ("group", group.into()),
                    ("is_latest", Json::Bool(latest)),
                    ("now", Json::Int(now)),
                ]),
                error,
                level: None,
            }),
    );
    let expires_at = |made: i64| made + INVITE_VALIDITY;
    let invites = [
        (
            "invitación hecha con un corte de 24 horas",
            20,
            Group::Inviters,
            M0 + DAY,
            None,
        ),
        (
            "invitación hecha con un corte de más de 24 horas",
            20,
            Group::Inviters,
            M0 + DAY + 1,
            Some(ErrorCode::CutStale),
        ),
        (
            "invitación con 19 compromisos",
            19,
            Group::Inviters,
            M0,
            Some(ErrorCode::CutTooSmall),
        ),
        (
            "invitación con el corte de un nivel",
            20,
            Group::Level1,
            M0,
            Some(ErrorCode::CutGroup),
        ),
    ];
    rules.extend(invites.into_iter().map(|(name, n, group, made, error)| {
        let cut = entry("cut", &cut_body(group, 1, M0, None, n), &[]);
        Rule {
            name,
            rule: "invite_cut",
            input: obj(vec![
                ("cut", cut.to_canonical_string().into()),
                ("expires_at", Json::Int(expires_at(made))),
            ]),
            error,
            level: None,
        }
    }));
    rules
}

/// Nombre, cuenta, instante, entradas, con cambio de llave y nivel esperado.
type LevelCase = (&'static str, u8, i64, Vec<Json>, bool, i64);

fn level_rules() -> Vec<Rule> {
    let record = |who: u8, level: i64, from: i64| {
        let mut fields = vec![
            ("account", pkh(who)),
            ("level", Json::Int(level)),
            ("valid_from", Json::Int(from)),
            ("valid_until", Json::Int(from + ACCOUNT_VALIDITY)),
        ];
        if level > 1 {
            fields.push(("level_until", Json::Int(from + LEVEL_VALIDITY)));
        }
        obj(fields)
    };
    let rotation = obj(vec![
        ("account", pkh(ACCOUNT)),
        ("new_account", pkh(NEW_ACCOUNT)),
        ("effective_at", Json::Int(M0 + 4 * DAY)),
    ]);
    let two = || record(ACCOUNT, 2, M0);
    let cases: Vec<LevelCase> = vec![
        ("nivel 2 recién dado", ACCOUNT, M0, vec![two()], false, 2),
        ("antes de valer", ACCOUNT, M0 - 1, vec![two()], false, 0),
        (
            "nivel 2 vencido cuenta como 1",
            ACCOUNT,
            M0 + LEVEL_VALIDITY,
            vec![two()],
            false,
            1,
        ),
        (
            "entrada vencida",
            ACCOUNT,
            M0 + ACCOUNT_VALIDITY,
            vec![two()],
            false,
            0,
        ),
        (
            "cuenta la más reciente aunque baje",
            ACCOUNT,
            M0 + DAY,
            vec![record(ACCOUNT, 1, M0 + DAY), two()],
            false,
            1,
        ),
        (
            "una entrada nueva no cambia lo anterior",
            ACCOUNT,
            M0 + DAY - 1,
            vec![record(ACCOUNT, 1, M0 + DAY), two()],
            false,
            2,
        ),
        (
            "la llave retirada pierde el nivel",
            ACCOUNT,
            M0 + 4 * DAY,
            vec![two()],
            true,
            0,
        ),
        (
            "la llave retirada valía antes del cambio",
            ACCOUNT,
            M0 + 4 * DAY - 1,
            vec![two()],
            true,
            2,
        ),
        (
            "la llave nueva hereda el nivel",
            NEW_ACCOUNT,
            M0 + 4 * DAY,
            vec![two()],
            true,
            2,
        ),
        (
            "la llave nueva no vale antes del cambio",
            NEW_ACCOUNT,
            M0 + 4 * DAY - 1,
            vec![two()],
            true,
            0,
        ),
        ("sin entradas", STRANGER, M0, vec![two()], false, 0),
    ];
    cases
        .into_iter()
        .map(|(name, who, at, entries, rotated, level)| Rule {
            name,
            rule: "level",
            input: obj(vec![
                ("account", pkh(who)),
                ("at", Json::Int(at)),
                ("entries", Json::Array(entries)),
                (
                    "rotations",
                    Json::Array(if rotated {
                        vec![rotation.clone()]
                    } else {
                        vec![]
                    }),
                ),
            ]),
            error: None,
            level: Some(level),
        })
        .collect()
}

/// Tamaño: la prueba se describe por su número de bytes a cero, para no guardar un
/// vector de 1 MiB.
fn size_rules() -> Vec<Rule> {
    let entry = account_entry(&account_body(2, M0 / EPOCH, M0)).to_canonical_string();
    let half = i64::try_from(MAX_ENTRY_BYTES / 2).unwrap_or(0);
    [
        ("prueba de 400 KB", 400_000, None),
        (
            "entrada de más de 1 MiB",
            half,
            Some(ErrorCode::EntryTooLarge),
        ),
    ]
    .into_iter()
    .map(|(name, bytes, error)| Rule {
        name,
        rule: "size",
        input: obj(vec![
            ("entry", entry.as_str().into()),
            ("proof_zero_bytes", Json::Int(bytes)),
        ]),
        error,
        level: None,
    })
    .collect()
}

/// Genera `spec/vectors/list.json`.
///
/// # Errors
/// Si un caso válido no lo es: los casos definidos aquí serían incoherentes.
pub fn generate_list_suite() -> Result<String, CoreError> {
    let ctx = vector_context();
    let mut valid = Vec::new();
    for (name, e) in valid_cases() {
        let raw = e.to_canonical_string();
        let checked = check_entry(raw.as_bytes(), &ctx)?;
        valid.push(obj(vec![
            ("name", name.into()),
            ("entry", raw.into()),
            ("expect", obj(vec![("id", hx(checked.id()))])),
        ]));
    }
    let invalid = invalid_cases()
        .into_iter()
        .map(|(name, raw, code)| {
            obj(vec![
                ("name", name.into()),
                ("entry", raw.into()),
                ("expect", obj(vec![("error", code.as_str().into())])),
            ])
        })
        .collect();
    let rules = reception_rules()
        .into_iter()
        .chain(cancel_rules())
        .chain(witness_set_rules())
        .chain(cut_rules())
        .chain(level_rules())
        .chain(size_rules())
        .map(|r| {
            let expect = match (r.error, r.level) {
                (Some(code), _) => ("error", code.as_str().into()),
                (None, Some(level)) => ("level", Json::Int(level)),
                (None, None) => ("ok", Json::Bool(true)),
            };
            obj(vec![
                ("name", r.name.into()),
                ("rule", r.rule.into()),
                ("input", r.input),
                ("expect", obj(vec![expect])),
            ])
        })
        .collect();
    let suite = obj(vec![
        ("suite", "list".into()),
        ("protocol", Json::Int(crate::list::LIST_VERSION)),
        (
            "note",
            "Generado por `pnpm vectors:gen`. Lista de verificación (docs/06 §11). Las pruebas son bytes de relleno: aquí no se comprueban. Llaves y compromisos sintéticos y solo de prueba. Cambiar un vector exige ADR.".into(),
        ),
        ("context", context_json(&ctx)),
        ("valid", Json::Array(valid)),
        ("invalid", Json::Array(invalid)),
        ("rules", Json::Array(rules)),
    ]);
    let mut text = suite.to_canonical_string();
    text.push('\n');
    Ok(text)
}

type Object = BTreeMap<String, Json>;

fn str_of<'a>(o: &'a Object, name: &str) -> &'a str {
    o.get(name).and_then(Json::as_str).unwrap_or("?")
}

/// Resultado de una regla: nivel (0 si no aplica o no tiene) o código de error.
/// `None` si el vector está mal formado.
fn run_rule(v: &Object, ctx: &MemoryListContext) -> Option<Result<i64, CoreError>> {
    let input = v.get("input")?.as_object()?;
    let int = |o: &Object, name: &str| o.get(name)?.as_int();
    let bytes = |o: &Object, name: &str| decode_fixed::<32>(o.get(name)?.as_str()?, name).ok();
    let entry_of = |name: &str| check_entry(input.get(name)?.as_str()?.as_bytes(), ctx).ok();
    let cut_of = |name: &str| -> Option<([u8; 32], Cut)> {
        let e = entry_of(name)?;
        match e.body() {
            Body::Cut(c) => Some((*e.id(), c.clone())),
            _ => None,
        }
    };
    match str_of(v, "rule") {
        "reception" => Some(check_reception(&entry_of("entry")?, int(input, "now")?).map(|()| 0)),
        "cancel" => {
            let (rotate, cancel) = (entry_of("rotate")?, entry_of("cancel")?);
            match (rotate.body(), cancel.body()) {
                (Body::Rotate(r), Body::RotateCancel(c)) => {
                    Some(check_cancel(rotate.id(), r, c).map(|()| 0))
                }
                _ => None,
            }
        }
        "witness_set_replacement" => Some(
            check_witness_set_replacement(&entry_of("current")?, &entry_of("candidate")?)
                .map(|()| 0),
        ),
        "cut_successor" => {
            let (prev_id, prev) = cut_of("prev")?;
            let (_, next) = cut_of("next")?;
            let current = input
                .get("current")?
                .as_array()?
                .iter()
                .map(|c| decode_fixed::<32>(c.as_str()?, "current").ok())
                .collect::<Option<Vec<_>>>()?;
            let is_current = |c: &[u8; 32]| current.contains(c);
            Some(check_cut_successor(&prev_id, &prev, &next, &is_current).map(|()| 0))
        }
        "account_cut" => {
            let (_, cut) = cut_of("cut")?;
            let group = Group::parse(str_of(input, "group"))?;
            let latest = input.get("is_latest")?.as_bool()?;
            Some(check_account_cut(&cut, group, latest, int(input, "now")?).map(|()| 0))
        }
        "invite_cut" => {
            let (_, cut) = cut_of("cut")?;
            Some(check_invite_cut(&cut, int(input, "expires_at")?).map(|()| 0))
        }
        "size" => {
            let zeros = usize::try_from(int(input, "proof_zero_bytes")?)
                .ok()
                .filter(|n| *n <= MAX_ENTRY_BYTES)?;
            let base = Json::parse(input.get("entry")?.as_str()?.as_bytes()).ok()?;
            let full = with(&base, "proof", Some("00".repeat(zeros).into()));
            Some(check_entry(&full.to_canonical_vec(), ctx).map(|_| 0))
        }
        "level" => {
            let entries = input
                .get("entries")?
                .as_array()?
                .iter()
                .map(|e| {
                    let e = e.as_object()?;
                    Some(AccountRecord {
                        account: bytes(e, "account")?,
                        level: u8::try_from(int(e, "level")?).ok()?,
                        valid_from: int(e, "valid_from")?,
                        level_until: int(e, "level_until"),
                        valid_until: int(e, "valid_until")?,
                    })
                })
                .collect::<Option<Vec<_>>>()?;
            let rotations = input
                .get("rotations")?
                .as_array()?
                .iter()
                .map(|r| {
                    let r = r.as_object()?;
                    Some(RotationRecord {
                        account: bytes(r, "account")?,
                        new_account: bytes(r, "new_account")?,
                        effective_at: int(r, "effective_at")?,
                    })
                })
                .collect::<Option<Vec<_>>>()?;
            let level = level_at(
                &bytes(input, "account")?,
                int(input, "at")?,
                &entries,
                &rotations,
            );
            Some(Ok(level.map_or(0, i64::from)))
        }
        _ => None,
    }
}

/// Ejecuta una suite de la lista ya analizada.
pub(crate) fn run(suite: &Object, report: &mut SuiteReport) {
    let Some(ctx) = suite.get("context").and_then(load_context) else {
        report.failures.push("context ausente o mal formado".into());
        return;
    };
    for (list, want_ok) in [("valid", true), ("invalid", false), ("rules", true)] {
        let Some(items) = suite.get(list).and_then(Json::as_array) else {
            report.failures.push(format!("falta la lista {list}"));
            continue;
        };
        for v in items {
            let empty = Object::new();
            let v = v.as_object().unwrap_or(&empty);
            let expect = v.get("expect").and_then(Json::as_object).unwrap_or(&empty);
            let (got, expected) = if list == "rules" {
                let got = match run_rule(v, &ctx) {
                    Some(Ok(level)) if expect.contains_key("level") => format!("nivel {level}"),
                    Some(Ok(_)) => "ok".to_owned(),
                    Some(Err(e)) => e.code.to_string(),
                    None => "vector mal formado".to_owned(),
                };
                let expected = match expect.get("level").and_then(Json::as_int) {
                    Some(level) => format!("nivel {level}"),
                    None if expect.contains_key("ok") => "ok".to_owned(),
                    None => str_of(expect, "error").to_owned(),
                };
                (got, expected)
            } else {
                let got = match check_entry(str_of(v, "entry").as_bytes(), &ctx) {
                    Ok(e) => hex::encode(e.id()),
                    Err(e) => e.code.to_string(),
                };
                let field = if want_ok { "id" } else { "error" };
                (got, str_of(expect, field).to_owned())
            };
            if got == expected {
                report.passed += 1;
            } else {
                report.failures.push(format!(
                    "[{list}] {}: se esperaba {expected} y se obtuvo {got}",
                    str_of(v, "name")
                ));
            }
        }
    }
}
