//! Vectores dorados de la validación universal y de los tipos (`spec/vectors/validation.json`).
//!
//! El archivo incluye el contexto (llaves del registro y de operadores, delegaciones y
//! atestaciones) para que cualquier implementación lo cargue en memoria y obtenga los
//! mismos resultados. Hay un vector inválido por cada regla de rechazo.

use std::collections::BTreeMap;

use social_crypto::{SecretKey32, SigningKey};

use crate::kinds::{DAY, ROTATE_DELAY};
use crate::list::{last_mark, next_mark};
use crate::vectors::SuiteReport;
use crate::{
    Attestation, CoreError, DeviceGrant, ErrorCode, Json, Tag, UnsignedEvent, ValidationContext,
    validate_event,
};

/// Contexto de validación en memoria. Lo usan los vectores, las pruebas y el cliente.
#[derive(Debug, Default, Clone)]
pub struct MemoryContext {
    /// Llaves del registro.
    pub registry_keys: Vec<[u8; 32]>,
    /// Llaves de operadores.
    pub operator_keys: Vec<[u8; 32]>,
    /// Historial de delegaciones por (cuenta, dispositivo), en el orden en que se dieron.
    pub grants: BTreeMap<([u8; 32], [u8; 32]), Vec<DeviceGrant>>,
    /// Atestaciones por cuenta.
    pub attestations: BTreeMap<[u8; 32], Vec<Attestation>>,
}

impl ValidationContext for MemoryContext {
    fn is_registry_key(&self, key: &[u8; 32]) -> bool {
        self.registry_keys.contains(key)
    }
    fn is_operator_key(&self, key: &[u8; 32]) -> bool {
        self.operator_keys.contains(key)
    }
    fn device_grant(&self, account: &[u8; 32], device: &[u8; 32], at: i64) -> Option<DeviceGrant> {
        let history = self.grants.get(&(*account, *device))?;
        history
            .iter()
            .filter(|g| g.granted_at <= at)
            .max_by_key(|g| g.granted_at)
            .or_else(|| history.iter().min_by_key(|g| g.granted_at))
            .cloned()
    }
    fn attestation(&self, account: &[u8; 32], at: i64) -> Option<Attestation> {
        self.attestations
            .get(account)?
            .iter()
            .filter(|a| a.valid_from <= at && at < a.expires_at)
            .max_by_key(|a| (a.valid_from, std::cmp::Reverse(a.level)))
            .copied()
    }
}

/// Instante de referencia del contexto de `validation.json`.
pub const T0: i64 = 1_790_000_000;
/// Zona de prueba válida.
pub const ZONE: &str = "z_3k9dq7m2x4pa";
/// Identificador de contenido de prueba válido.
pub const CID: &str = "b3_afurvqfaykmqtj5r2xhj5kxprhmpfwoxwoxqkhqpbdddpqhsvqfq";
/// Número de llaves de prueba que usa el contexto (de 1 a este valor).
pub const TEST_KEYS: u8 = 16;

fn key(n: u8) -> SigningKey {
    let mut seed = [0u8; 32];
    seed[0] = n;
    seed[31] = 0xa7;
    SigningKey::from_seed(&SecretKey32::from_bytes(seed))
}

fn pk(n: u8) -> [u8; 32] {
    key(n).verifying_key().to_bytes()
}

fn pkh(n: u8) -> String {
    hex::encode(pk(n))
}

/// Llave pública de prueba número `n` del contexto de `validation.json`.
#[must_use]
pub fn test_public_key(n: u8) -> [u8; 32] {
    pk(n)
}

/// Firma con la llave de prueba número `n` (para el fuzzing de la validación).
///
/// # Errors
/// El error de [`UnsignedEvent::sign`].
pub fn sign_with_test_key(unsigned: UnsignedEvent, n: u8) -> Result<crate::Event, CoreError> {
    unsigned.sign(&key(n))
}

// Papeles de las llaves de prueba.
const ROOT_A: u8 = 1; // cuenta de nivel 3
const DEV_A: u8 = 2; // dispositivo de A con todos los tipos
const ROOT_B: u8 = 3; // cuenta de nivel 1
const DEV_B: u8 = 4; // dispositivo de B
const REGISTRY: u8 = 5;
const OPERATOR: u8 = 6;
const ROOT_C: u8 = 7; // cuenta sin atestación
const DEV_A_REVOKED: u8 = 8;
const DEV_A_EXPIRED: u8 = 9;
const DEV_A_REACT_ONLY: u8 = 10;
const STRANGER: u8 = 11;
const DEV_A_RENEWED: u8 = 12; // delegación renovada: dos device.grant sucesivos
const DEV_A_ROOT_CAP: u8 = 13; // delegación con un tipo que un dispositivo no firma
const ROOT_UP: u8 = 14; // nivel 1 y luego nivel 2, solapadas (D-25)
const ROOT_DOWN: u8 = 15; // nivel 2 y luego nivel 1, solapadas (D-25)
const DEV_OPERATOR: u8 = 16; // dispositivo del operador, que no tiene atestación

const ALL_DEVICE_KINDS: [&str; 8] = [
    "auth.request",
    "account.profile",
    "post.create",
    "post.delete",
    "post.repost",
    "reaction.set",
    "follow.set",
    "report.create",
];

fn obj(pairs: Vec<(&str, Json)>) -> Json {
    Json::Object(pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

fn context_json() -> Json {
    let grant =
        |account: u8, device: u8, caps: &[&str], from: i64, to: i64, revoked: Option<i64>| {
            let mut fields = vec![
                ("account", pkh(account).into()),
                ("device", pkh(device).into()),
                (
                    "caps",
                    Json::Array(caps.iter().map(|c| (*c).into()).collect()),
                ),
                ("granted_at", Json::Int(from)),
                ("expires_at", Json::Int(to)),
            ];
            if let Some(r) = revoked {
                fields.push(("revoked_at", Json::Int(r)));
            }
            obj(fields)
        };
    let att = |account: u8, level: i64, from: i64, to: i64| {
        obj(vec![
            ("account", pkh(account).into()),
            ("level", Json::Int(level)),
            ("valid_from", Json::Int(from)),
            ("expires_at", Json::Int(to)),
        ])
    };
    obj(vec![
        ("registry_keys", Json::Array(vec![pkh(REGISTRY).into()])),
        ("operator_keys", Json::Array(vec![pkh(OPERATOR).into()])),
        (
            "grants",
            Json::Array(vec![
                grant(
                    ROOT_A,
                    DEV_A,
                    &ALL_DEVICE_KINDS,
                    T0 - DAY,
                    T0 + 30 * DAY,
                    None,
                ),
                grant(
                    ROOT_B,
                    DEV_B,
                    &ALL_DEVICE_KINDS,
                    T0 - DAY,
                    T0 + 30 * DAY,
                    None,
                ),
                grant(
                    ROOT_A,
                    DEV_A_REVOKED,
                    &ALL_DEVICE_KINDS,
                    T0 - DAY,
                    T0 + 30 * DAY,
                    Some(T0 - 60),
                ),
                grant(
                    ROOT_A,
                    DEV_A_EXPIRED,
                    &ALL_DEVICE_KINDS,
                    T0 - 20 * DAY,
                    T0 - DAY,
                    None,
                ),
                grant(
                    ROOT_A,
                    DEV_A_RENEWED,
                    &ALL_DEVICE_KINDS,
                    T0 - 20 * DAY,
                    T0 + 10 * DAY,
                    None,
                ),
                grant(
                    ROOT_A,
                    DEV_A_RENEWED,
                    &ALL_DEVICE_KINDS,
                    T0 - DAY,
                    T0 + 60 * DAY,
                    None,
                ),
                // Un almacén correcto nunca guarda esta delegación (su device.grant es
                // inválido), pero el paso 5 no debe depender de ello.
                grant(
                    ROOT_A,
                    DEV_A_ROOT_CAP,
                    &["account.rotate", "device.grant"],
                    T0 - DAY,
                    T0 + 30 * DAY,
                    None,
                ),
                grant(
                    OPERATOR,
                    DEV_OPERATOR,
                    &ALL_DEVICE_KINDS,
                    T0 - DAY,
                    T0 + 30 * DAY,
                    None,
                ),
                grant(
                    ROOT_A,
                    DEV_A_REACT_ONLY,
                    &["reaction.set"],
                    T0 - DAY,
                    T0 + 30 * DAY,
                    None,
                ),
            ]),
        ),
        (
            "attestations",
            Json::Array(vec![
                att(ROOT_A, 3, T0 - 10 * DAY, T0 + 30 * DAY),
                att(ROOT_B, 1, T0 - 10 * DAY, T0 + 30 * DAY),
                // Solapadas (D-25, ADR-027): cuenta la de valid_from mayor. El orden de la
                // lista pone primero la que no cuenta.
                att(ROOT_UP, 1, T0 - 10 * DAY, T0 + 30 * DAY),
                att(ROOT_UP, 2, T0 - 5 * DAY, T0 + 30 * DAY),
                att(ROOT_DOWN, 2, T0 - 10 * DAY, T0 + 30 * DAY),
                att(ROOT_DOWN, 1, T0 - 5 * DAY, T0 + 30 * DAY),
            ]),
        ),
    ])
}

fn hex32(s: &str) -> Option<[u8; 32]> {
    let mut out = [0u8; 32];
    hex::decode_to_slice(s, &mut out).ok()?;
    Some(out)
}

/// Construye el contexto en memoria de un archivo de vectores de validación ya analizado.
#[must_use]
pub fn load_context(suite: &Json) -> Option<MemoryContext> {
    load_context_object(suite.as_object()?.get("context")?)
}

fn load_context_object(ctx: &Json) -> Option<MemoryContext> {
    let o = ctx.as_object()?;
    let keys = |name: &str| -> Option<Vec<[u8; 32]>> {
        o.get(name)?
            .as_array()?
            .iter()
            .map(|k| hex32(k.as_str()?))
            .collect()
    };
    let mut out = MemoryContext {
        registry_keys: keys("registry_keys")?,
        operator_keys: keys("operator_keys")?,
        ..MemoryContext::default()
    };
    for g in o.get("grants")?.as_array()? {
        let g = g.as_object()?;
        let caps = g
            .get("caps")?
            .as_array()?
            .iter()
            .map(|c| c.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()?;
        out.grants
            .entry((
                hex32(g.get("account")?.as_str()?)?,
                hex32(g.get("device")?.as_str()?)?,
            ))
            .or_default()
            .push(DeviceGrant {
                caps,
                granted_at: g.get("granted_at")?.as_int()?,
                expires_at: g.get("expires_at")?.as_int()?,
                revoked_at: g.get("revoked_at").and_then(Json::as_int),
            });
    }
    for a in o.get("attestations")?.as_array()? {
        let a = a.as_object()?;
        out.attestations
            .entry(hex32(a.get("account")?.as_str()?)?)
            .or_default()
            .push(Attestation {
                level: u8::try_from(a.get("level")?.as_int()?).ok()?,
                valid_from: a.get("valid_from")?.as_int()?,
                expires_at: a.get("expires_at")?.as_int()?,
            });
    }
    Some(out)
}

/// Firma un evento de prueba: `account` es la cuenta y `signer` la llave que firma.
fn ev(account: u8, signer: u8, at: i64, kind: &str, content: Json) -> Result<String, CoreError> {
    ev_tags(account, signer, at, kind, vec![], content)
}

fn ev_tags(
    account: u8,
    signer: u8,
    at: i64,
    kind: &str,
    tags: Vec<Tag>,
    content: Json,
) -> Result<String, CoreError> {
    let content = match content {
        Json::Object(m) => m,
        _ => BTreeMap::new(),
    };
    let unsigned = UnsignedEvent {
        account: pk(account),
        signer: pk(signer),
        created_at: at,
        kind: kind.into(),
        tags,
        content,
    };
    Ok(unsigned.sign(&key(signer))?.to_json().to_canonical_string())
}

fn zone(mode: &str) -> Json {
    obj(vec![("id", ZONE.into()), ("mode", mode.into())])
}

fn post(text: &str) -> Vec<(&'static str, Json)> {
    vec![
        ("text", text.into()),
        ("lang", "es".into()),
        ("zone", zone("home")),
    ]
}

fn with(mut base: Vec<(&'static str, Json)>, extra: Vec<(&'static str, Json)>) -> Json {
    for (k, v) in extra {
        base.retain(|(bk, _)| *bk != k);
        base.push((k, v));
    }
    obj(base)
}

fn without(base: Vec<(&'static str, Json)>, field: &str) -> Json {
    obj(base.into_iter().filter(|(k, _)| *k != field).collect())
}

const EVENT_ID: &str = "4b2a3b6c1f0e9d8c7b6a5f4e3d2c1b0a99887766554433221100ffeeddccbbaa";

fn valid_cases() -> Result<Vec<(&'static str, String)>, CoreError> {
    let rotate = obj(vec![
        ("new_account", pkh(STRANGER).into()),
        ("effective_at", Json::Int(next_mark(T0 + ROTATE_DELAY))),
    ]);
    Ok(vec![
        (
            "post.create de un dispositivo delegado",
            ev(ROOT_A, DEV_A, T0, "post.create", obj(post("Hola barrio")))?,
        ),
        (
            "post.create con etiquetas, imágenes y nivel 3",
            ev_tags(
                ROOT_A,
                DEV_A,
                T0,
                "post.create",
                vec![Tag::Topic("vecinos".into()), Tag::Mention(pk(ROOT_B))],
                with(
                    post("Mira esto #vecinos"),
                    vec![("media", Json::Array(vec![CID.into()]))],
                ),
            )?,
        ),
        (
            "post.create solo con imagen",
            ev(
                ROOT_A,
                DEV_A,
                T0,
                "post.create",
                with(post(""), vec![("media", Json::Array(vec![CID.into()]))]),
            )?,
        ),
        (
            "respuesta con reply_to y root",
            ev(
                ROOT_A,
                DEV_A,
                T0,
                "post.create",
                with(
                    post("De acuerdo"),
                    vec![
                        ("reply_to", EVENT_ID.into()),
                        ("root", EVENT_ID.into()),
                        ("quote", EVENT_ID.into()),
                    ],
                ),
            )?,
        ),
        (
            "post.create de nivel 1 sin imágenes",
            ev(ROOT_B, DEV_B, T0, "post.create", obj(post("Hola")))?,
        ),
        (
            "post.create con 500 grafemas compuestos",
            ev(
                ROOT_A,
                DEV_A,
                T0,
                "post.create",
                obj(post(&"👩‍👩‍👧".repeat(500))),
            )?,
        ),
        (
            "account.profile firmado por la raíz",
            ev(
                ROOT_A,
                ROOT_A,
                T0,
                "account.profile",
                obj(vec![
                    ("name", "Ana".into()),
                    ("bio", "Vecina de Chapinero".into()),
                    ("avatar", CID.into()),
                ]),
            )?,
        ),
        (
            "avatar con dos atestaciones solapadas: cuenta la más reciente, de nivel 2",
            ev(
                ROOT_UP,
                ROOT_UP,
                T0,
                "account.profile",
                obj(vec![("avatar", CID.into())]),
            )?,
        ),
        (
            "account.profile vacío firmado por un dispositivo",
            ev(ROOT_A, DEV_A, T0, "account.profile", obj(vec![]))?,
        ),
        (
            "device.grant de 90 días",
            ev(
                ROOT_A,
                ROOT_A,
                T0,
                "device.grant",
                obj(vec![
                    ("device", pkh(STRANGER).into()),
                    (
                        "caps",
                        Json::Array(vec!["post.create".into(), "reaction.set".into()]),
                    ),
                    ("expires_at", Json::Int(T0 + 90 * DAY)),
                    ("label", "Portátil".into()),
                ]),
            )?,
        ),
        (
            "device.revoke",
            ev(
                ROOT_A,
                ROOT_A,
                T0,
                "device.revoke",
                obj(vec![("device", pkh(DEV_A).into())]),
            )?,
        ),
        (
            "post.delete",
            ev(
                ROOT_A,
                DEV_A,
                T0,
                "post.delete",
                obj(vec![("target", EVENT_ID.into())]),
            )?,
        ),
        (
            "post.repost",
            ev(
                ROOT_A,
                DEV_A,
                T0,
                "post.repost",
                obj(vec![("target", EVENT_ID.into())]),
            )?,
        ),
        (
            "reaction.set like",
            ev(
                ROOT_A,
                DEV_A,
                T0,
                "reaction.set",
                obj(vec![("target", EVENT_ID.into()), ("value", "like".into())]),
            )?,
        ),
        (
            "reaction.set vacía con dispositivo de alcance limitado",
            ev(
                ROOT_A,
                DEV_A_REACT_ONLY,
                T0,
                "reaction.set",
                obj(vec![("target", EVENT_ID.into()), ("value", "".into())]),
            )?,
        ),
        (
            "follow.set",
            ev(
                ROOT_A,
                DEV_A,
                T0,
                "follow.set",
                obj(vec![
                    ("target_account", pkh(ROOT_B).into()),
                    ("value", Json::Bool(true)),
                ]),
            )?,
        ),
        (
            "report.create",
            ev(
                ROOT_A,
                DEV_A,
                T0,
                "report.create",
                obj(vec![
                    ("target", EVENT_ID.into()),
                    ("reason", "spam".into()),
                    ("note", "Publicidad repetida".into()),
                ]),
            )?,
        ),
        (
            "auth.request",
            ev(
                ROOT_A,
                DEV_A,
                T0,
                "auth.request",
                obj(vec![
                    ("purpose", "account_status".into()),
                    ("nonce", EVENT_ID.into()),
                ]),
            )?,
        ),
        (
            "account.presence del registro",
            ev(
                REGISTRY,
                REGISTRY,
                T0,
                "account.presence",
                obj(vec![
                    ("account", pkh(ROOT_A).into()),
                    ("challenge", "ch_01".into()),
                    ("passed_at", Json::Int(T0 - 5)),
                ]),
            )?,
        ),
        (
            "account.rotate por la raíz con 72 horas",
            ev(ROOT_A, ROOT_A, T0, "account.rotate", rotate.clone())?,
        ),
        (
            "account.rotate de recuperación firmada por el registro",
            ev(ROOT_C, REGISTRY, T0, "account.rotate", rotate)?,
        ),
        (
            "mod.action de un operador",
            ev(
                OPERATOR,
                OPERATOR,
                T0,
                "mod.action",
                obj(vec![
                    ("target", EVENT_ID.into()),
                    ("action", "hide".into()),
                    ("reason_code", "harassment".into()),
                ]),
            )?,
        ),
        (
            "mod.action que deshace otra",
            ev(OPERATOR, OPERATOR, T0, "mod.action", moderate("restore"))?,
        ),
        (
            "mod.action sobre una imagen",
            ev(
                OPERATOR,
                OPERATOR,
                T0,
                "mod.action",
                moderate("block_media"),
            )?,
        ),
        (
            "auth.request de un operador, sin atestación",
            ev(
                OPERATOR,
                DEV_OPERATOR,
                T0,
                "auth.request",
                obj(vec![
                    ("purpose", "read_reports".into()),
                    ("nonce", EVENT_ID.into()),
                ]),
            )?,
        ),
        (
            "auth.request firmado por la raíz de un operador",
            ev(
                OPERATOR,
                OPERATOR,
                T0,
                "auth.request",
                obj(vec![
                    ("purpose", "dismiss_reports".into()),
                    ("nonce", EVENT_ID.into()),
                ]),
            )?,
        ),
        (
            "auth.request firmado por la raíz de una cuenta con nivel",
            ev(
                ROOT_A,
                ROOT_A,
                T0,
                "auth.request",
                obj(vec![
                    ("purpose", "read_mine".into()),
                    ("nonce", EVENT_ID.into()),
                ]),
            )?,
        ),
        (
            "device.grant de un operador, sin atestación",
            ev(
                OPERATOR,
                OPERATOR,
                T0,
                "device.grant",
                obj(vec![
                    ("device", pkh(STRANGER).into()),
                    ("caps", Json::Array(vec!["auth.request".into()])),
                    ("expires_at", Json::Int(T0 + 90 * DAY)),
                    ("label", "Portátil".into()),
                ]),
            )?,
        ),
        (
            "device.revoke de un operador, sin atestación",
            ev(
                OPERATOR,
                OPERATOR,
                T0,
                "device.revoke",
                obj(vec![("device", pkh(DEV_OPERATOR).into())]),
            )?,
        ),
        (
            "tipo desconocido firmado por la raíz: pasa la validación universal",
            ev(
                ROOT_A,
                ROOT_A,
                T0,
                "test.future_kind",
                obj(vec![("anything", Json::Int(1))]),
            )?,
        ),
        (
            "evento anterior a la renovación de la delegación",
            ev(
                ROOT_A,
                DEV_A_RENEWED,
                T0 - 2 * DAY,
                "post.create",
                obj(post("Hola")),
            )?,
        ),
        (
            "evento posterior a la renovación de la delegación",
            ev(ROOT_A, DEV_A_RENEWED, T0, "post.create", obj(post("Hola")))?,
        ),
    ])
}

fn moderate(action: &str) -> Json {
    obj(vec![
        ("target", EVENT_ID.into()),
        ("action", action.into()),
        ("reason_code", "spam".into()),
    ])
}

fn invalid_cases() -> Result<Vec<(&'static str, String, ErrorCode)>, CoreError> {
    use ErrorCode as E;
    let rotate_soon = obj(vec![
        ("new_account", pkh(STRANGER).into()),
        ("effective_at", Json::Int(last_mark(T0 + ROTATE_DELAY))),
    ]);
    // Pasadas las 72 horas, pero no a una hora fija.
    let rotate_off_mark = obj(vec![
        ("new_account", pkh(STRANGER).into()),
        ("effective_at", Json::Int(T0 + ROTATE_DELAY)),
    ]);
    let grant_91 = obj(vec![
        ("device", pkh(STRANGER).into()),
        ("caps", Json::Array(vec!["post.create".into()])),
        ("expires_at", Json::Int(T0 + 90 * DAY + 1)),
        ("label", "Teléfono".into()),
    ]);
    let five_media = Json::Array(vec![CID.into(); 5]);
    Ok(vec![
        // Paso 2: esquema del tipo.
        (
            "post.create sin zona",
            ev(
                ROOT_A,
                DEV_A,
                T0,
                "post.create",
                without(post("Hola"), "zone"),
            )?,
            E::Schema,
        ),
        (
            "identificador de zona inválido",
            ev(
                ROOT_A,
                DEV_A,
                T0,
                "post.create",
                with(
                    post("Hola"),
                    vec![(
                        "zone",
                        obj(vec![("id", "z_LOWERCASEX".into()), ("mode", "home".into())]),
                    )],
                ),
            )?,
            E::Schema,
        ),
        (
            "modo de zona desconocido",
            ev(
                ROOT_A,
                DEV_A,
                T0,
                "post.create",
                with(post("Hola"), vec![("zone", zone("everywhere"))]),
            )?,
            E::Schema,
        ),
        (
            "reply_to sin root",
            ev(
                ROOT_A,
                DEV_A,
                T0,
                "post.create",
                with(post("Hola"), vec![("reply_to", EVENT_ID.into())]),
            )?,
            E::Schema,
        ),
        (
            "publicación vacía",
            ev(ROOT_A, DEV_A, T0, "post.create", obj(post("")))?,
            E::Schema,
        ),
        (
            "idioma inválido",
            ev(
                ROOT_A,
                DEV_A,
                T0,
                "post.create",
                with(post("Hola"), vec![("lang", "Español".into())]),
            )?,
            E::Schema,
        ),
        (
            "reacción con valor desconocido",
            ev(
                ROOT_A,
                DEV_A,
                T0,
                "reaction.set",
                obj(vec![("target", EVENT_ID.into()), ("value", "love".into())]),
            )?,
            E::Schema,
        ),
        (
            "coordenadas en el contenido (I-2)",
            ev(
                ROOT_A,
                DEV_A,
                T0,
                "post.create",
                with(
                    post("Hola"),
                    vec![("lat", Json::Int(4)), ("lon", Json::Int(-74))],
                ),
            )?,
            E::UnknownField,
        ),
        (
            "texto sin normalizar a NFC",
            ev(ROOT_A, DEV_A, T0, "post.create", obj(post("cafe\u{301}")))?,
            E::TextNotNfc,
        ),
        // Límites del tipo.
        (
            "501 grafemas",
            ev(
                ROOT_A,
                DEV_A,
                T0,
                "post.create",
                obj(post(&"a".repeat(501))),
            )?,
            E::LimitExceeded,
        ),
        (
            "cinco imágenes",
            ev(
                ROOT_A,
                DEV_A,
                T0,
                "post.create",
                with(post("Hola"), vec![("media", five_media)]),
            )?,
            E::LimitExceeded,
        ),
        (
            "nombre de perfil de 51 caracteres",
            ev(
                ROOT_A,
                ROOT_A,
                T0,
                "account.profile",
                obj(vec![("name", "n".repeat(51).into())]),
            )?,
            E::LimitExceeded,
        ),
        (
            "delegación de más de 90 días",
            ev(ROOT_A, ROOT_A, T0, "device.grant", grant_91)?,
            E::LimitExceeded,
        ),
        (
            "rotación con menos de 72 horas",
            ev(ROOT_A, ROOT_A, T0, "account.rotate", rotate_soon)?,
            E::LimitExceeded,
        ),
        (
            "rotación fuera de una hora fija",
            ev(ROOT_A, ROOT_A, T0, "account.rotate", rotate_off_mark)?,
            E::Schema,
        ),
        // Paso 5: quién firma.
        (
            "post.create firmado por la raíz",
            ev(ROOT_A, ROOT_A, T0, "post.create", obj(post("Hola")))?,
            E::SignerRole,
        ),
        (
            "device.revoke firmado por un dispositivo",
            ev(
                ROOT_A,
                DEV_A,
                T0,
                "device.revoke",
                obj(vec![("device", pkh(DEV_A_EXPIRED).into())]),
            )?,
            E::SignerRole,
        ),
        (
            "presencia firmada por quien no es el registro",
            ev(
                STRANGER,
                STRANGER,
                T0,
                "account.presence",
                obj(vec![
                    ("account", pkh(STRANGER).into()),
                    ("challenge", "reto-1".into()),
                    ("passed_at", Json::Int(T0 - 60)),
                ]),
            )?,
            E::SignerRole,
        ),
        // Que la raíz pueda firmarlo no exime del nivel a quien no es operador.
        (
            "auth.request firmado por la raíz de una cuenta sin nivel",
            ev(
                STRANGER,
                STRANGER,
                T0,
                "auth.request",
                obj(vec![
                    ("purpose", "read_mine".into()),
                    ("nonce", EVENT_ID.into()),
                ]),
            )?,
            E::AttestationMissing,
        ),
        // Se retiró (ADR-044): es un tipo desconocido, y el registro no es una cuenta.
        (
            "account.attest firmado por el registro",
            ev(
                REGISTRY,
                REGISTRY,
                T0,
                "account.attest",
                obj(vec![
                    ("account", pkh(ROOT_A).into()),
                    ("level", Json::Int(3)),
                ]),
            )?,
            E::AttestationMissing,
        ),
        (
            "acción de moderación de quien no es operador",
            ev(
                ROOT_A,
                ROOT_A,
                T0,
                "mod.action",
                obj(vec![
                    ("target", EVENT_ID.into()),
                    ("action", "remove".into()),
                    ("reason_code", "spam".into()),
                ]),
            )?,
            E::SignerRole,
        ),
        (
            "acción de moderación firmada por el dispositivo del operador",
            ev(OPERATOR, DEV_OPERATOR, T0, "mod.action", moderate("hide"))?,
            E::SignerRole,
        ),
        (
            "acción de moderación desconocida",
            ev(OPERATOR, OPERATOR, T0, "mod.action", moderate("erase"))?,
            E::Schema,
        ),
        (
            "publicación de un operador, sin atestación",
            ev(OPERATOR, DEV_OPERATOR, T0, "post.create", obj(post("Hola")))?,
            E::AttestationMissing,
        ),
        (
            "dispositivo sin delegación",
            ev(ROOT_A, STRANGER, T0, "post.create", obj(post("Hola")))?,
            E::DelegationMissing,
        ),
        (
            "dispositivo revocado",
            ev(ROOT_A, DEV_A_REVOKED, T0, "post.create", obj(post("Hola")))?,
            E::DelegationRevoked,
        ),
        (
            "delegación caducada",
            ev(ROOT_A, DEV_A_EXPIRED, T0, "post.create", obj(post("Hola")))?,
            E::DelegationExpired,
        ),
        (
            "delegación anterior al evento",
            ev(
                ROOT_A,
                DEV_A,
                T0 - 2 * DAY,
                "post.create",
                obj(post("Hola")),
            )?,
            E::DelegationExpired,
        ),
        (
            "delegación que no cubre el tipo",
            ev(
                ROOT_A,
                DEV_A_REACT_ONLY,
                T0,
                "post.create",
                obj(post("Hola")),
            )?,
            E::DelegationScope,
        ),
        // Paso 6: atestación y nivel.
        (
            "cuenta sin atestación",
            ev(
                ROOT_C,
                ROOT_C,
                T0,
                "account.profile",
                obj(vec![("name", "Carla".into())]),
            )?,
            E::AttestationMissing,
        ),
        (
            "atestación caducada",
            ev(
                ROOT_B,
                ROOT_B,
                T0 + 31 * DAY,
                "account.profile",
                obj(vec![("name", "Bea".into())]),
            )?,
            E::AttestationMissing,
        ),
        (
            "imágenes con nivel 1",
            ev(
                ROOT_B,
                DEV_B,
                T0,
                "post.create",
                with(post("Hola"), vec![("media", Json::Array(vec![CID.into()]))]),
            )?,
            E::LevelInsufficient,
        ),
        (
            "avatar con nivel 1",
            ev(
                ROOT_B,
                ROOT_B,
                T0,
                "account.profile",
                obj(vec![("avatar", CID.into())]),
            )?,
            E::LevelInsufficient,
        ),
        (
            "avatar con dos atestaciones solapadas: cuenta la más reciente, de nivel 1",
            ev(
                ROOT_DOWN,
                ROOT_DOWN,
                T0,
                "account.profile",
                obj(vec![("avatar", CID.into())]),
            )?,
            E::LevelInsufficient,
        ),
        (
            "avatar antes de la atestación más reciente: cuenta la única vigente, de nivel 1",
            ev(
                ROOT_UP,
                ROOT_UP,
                T0 - 6 * DAY,
                "account.profile",
                obj(vec![("avatar", CID.into())]),
            )?,
            E::LevelInsufficient,
        ),
        // Precisiones de la revisión de F0-T07 (ADR-021).
        (
            "account.rotate firmado por un dispositivo",
            ev(
                ROOT_A,
                DEV_A_ROOT_CAP,
                T0,
                "account.rotate",
                obj(vec![
                    ("new_account", pkh(STRANGER).into()),
                    ("effective_at", Json::Int(next_mark(T0 + ROTATE_DELAY))),
                ]),
            )?,
            E::SignerRole,
        ),
        (
            "device.grant firmado por un dispositivo",
            ev(
                ROOT_A,
                DEV_A_ROOT_CAP,
                T0,
                "device.grant",
                grant_root_cap(STRANGER, "post.create"),
            )?,
            E::SignerRole,
        ),
        (
            "device.grant que delega account.rotate",
            ev(
                ROOT_A,
                ROOT_A,
                T0,
                "device.grant",
                grant_root_cap(STRANGER, "account.rotate"),
            )?,
            E::Schema,
        ),
        (
            "device.grant que delega account.presence",
            ev(
                ROOT_A,
                ROOT_A,
                T0,
                "device.grant",
                grant_root_cap(STRANGER, "account.presence"),
            )?,
            E::Schema,
        ),
        (
            "esquema del tipo antes que la firma",
            flip_sig(&ev(
                ROOT_A,
                DEV_A,
                T0,
                "post.create",
                with(post("Hola"), vec![("extra", Json::Bool(true))]),
            )?),
            E::UnknownField,
        ),
        (
            "cid con bits sobrantes distintos de cero",
            ev(
                ROOT_A,
                DEV_A,
                T0,
                "post.create",
                with(
                    post("Hola"),
                    vec![("media", Json::Array(vec![cid_with_last('r').into()]))],
                ),
            )?,
            E::Schema,
        ),
        (
            "etiqueta t sin NFC",
            ev_unchecked(
                ROOT_A,
                DEV_A,
                T0,
                "post.create",
                vec![Tag::Topic("cafe\u{301}".into())],
                obj(post("Hola")),
            ),
            E::TextNotNfc,
        ),
        // Orden con varios fallos (revisión de F0-T09): campos de la tabla, luego
        // campos desconocidos, luego reglas entre campos.
        (
            "fallo doble: campo desconocido y rotación con menos de 72 horas",
            ev(
                ROOT_A,
                ROOT_A,
                T0,
                "account.rotate",
                obj(vec![
                    ("new_account", pkh(STRANGER).into()),
                    ("effective_at", Json::Int(last_mark(T0 + ROTATE_DELAY))),
                    ("extra", Json::Bool(true)),
                ]),
            )?,
            E::UnknownField,
        ),
        (
            "fallo doble: label no textual y delegación de más de 90 días",
            ev(
                ROOT_A,
                ROOT_A,
                T0,
                "device.grant",
                obj(vec![
                    ("device", pkh(STRANGER).into()),
                    ("caps", Json::Array(vec!["post.create".into()])),
                    ("expires_at", Json::Int(T0 + 90 * DAY + 1)),
                    ("label", Json::Int(1)),
                ]),
            )?,
            E::Schema,
        ),
        (
            "challenge con un carácter de control",
            ev(
                REGISTRY,
                REGISTRY,
                T0,
                "account.presence",
                obj(vec![
                    ("account", pkh(ROOT_A).into()),
                    ("challenge", "ch\n01".into()),
                    ("passed_at", Json::Int(T0 - 5)),
                ]),
            )?,
            E::Schema,
        ),
    ])
}

fn grant_root_cap(device: u8, cap: &str) -> Json {
    obj(vec![
        ("device", pkh(device).into()),
        ("caps", Json::Array(vec![cap.into()])),
        ("expires_at", Json::Int(T0 + DAY)),
        ("label", "Teléfono".into()),
    ])
}

/// Cambia el primer carácter hexadecimal de la firma.
fn flip_sig(event: &str) -> String {
    const SIG: &str = "\"sig\":\"";
    match event.find(SIG) {
        Some(i) => {
            let at = i + SIG.len();
            let flipped = if event[at..].starts_with('0') {
                "1"
            } else {
                "0"
            };
            format!("{}{flipped}{}", &event[..at], &event[at + 1..])
        }
        None => event.to_owned(),
    }
}

fn cid_with_last(last: char) -> String {
    let mut s = CID[..CID.len() - 1].to_owned();
    s.push(last);
    s
}

/// Firma sin la validación de `sign`, para eventos que la envoltura rechaza.
fn ev_unchecked(
    account: u8,
    signer: u8,
    at: i64,
    kind: &str,
    tags: Vec<Tag>,
    content: Json,
) -> String {
    let content = match content {
        Json::Object(m) => m,
        _ => BTreeMap::new(),
    };
    UnsignedEvent {
        account: pk(account),
        signer: pk(signer),
        created_at: at,
        kind: kind.into(),
        tags,
        content,
    }
    .sign_unchecked(&key(signer))
    .to_json()
    .to_canonical_string()
}

/// Genera `spec/vectors/validation.json`.
///
/// # Errors
/// Solo si los casos definidos aquí son incoherentes.
pub fn generate_validation_suite() -> Result<String, CoreError> {
    let valid = valid_cases()?
        .into_iter()
        .map(|(name, event)| obj(vec![("name", name.into()), ("event", event.into())]))
        .collect();
    let invalid = invalid_cases()?
        .into_iter()
        .map(|(name, event, code)| {
            obj(vec![
                ("name", name.into()),
                ("event", event.into()),
                ("expect", obj(vec![("error", code.as_str().into())])),
            ])
        })
        .collect();
    let suite = obj(vec![
        ("suite", "validation".into()),
        ("protocol", Json::Int(crate::PROTOCOL_VERSION)),
        (
            "note",
            "Generado por `pnpm vectors:gen`. Validación universal (docs/06 §3, pasos 1 a 6) y tipos (§4) con el contexto en memoria de `context`. Llaves públicas y solo de prueba. Cambiar un vector exige ADR.".into(),
        ),
        ("context", context_json()),
        ("valid", Json::Array(valid)),
        ("invalid", Json::Array(invalid)),
    ]);
    let mut text = suite.to_canonical_string();
    text.push('\n');
    Ok(text)
}

/// Ejecuta una suite de validación ya analizada.
pub(crate) fn run(suite: &BTreeMap<String, Json>, report: &mut SuiteReport) {
    let Some(ctx) = suite.get("context").and_then(load_context_object) else {
        report.failures.push("context ausente o mal formado".into());
        return;
    };
    let list = |name: &str| {
        suite
            .get(name)
            .and_then(Json::as_array)
            .map(<[Json]>::to_vec)
            .unwrap_or_default()
    };
    for v in list("valid") {
        let name = v
            .as_object()
            .and_then(|o| o.get("name"))
            .and_then(Json::as_str)
            .unwrap_or("?");
        let raw = v
            .as_object()
            .and_then(|o| o.get("event"))
            .and_then(Json::as_str)
            .unwrap_or("");
        match validate_event(raw.as_bytes(), &ctx) {
            Ok(_) => report.passed += 1,
            Err(e) => report
                .failures
                .push(format!("[válido] {name}: rechazado con {e}")),
        }
    }
    for v in list("invalid") {
        let o = v.as_object();
        let name = o
            .and_then(|o| o.get("name"))
            .and_then(Json::as_str)
            .unwrap_or("?");
        let raw = o
            .and_then(|o| o.get("event"))
            .and_then(Json::as_str)
            .unwrap_or("");
        let expected = o
            .and_then(|o| o.get("expect"))
            .and_then(Json::as_object)
            .and_then(|e| e.get("error"))
            .and_then(Json::as_str)
            .unwrap_or("?");
        match validate_event(raw.as_bytes(), &ctx) {
            Ok(_) => report.failures.push(format!(
                "[inválido] {name}: se aceptó; se esperaba {expected}"
            )),
            Err(e) if e.code.as_str() == expected => report.passed += 1,
            Err(e) => report.failures.push(format!(
                "[inválido] {name}: se esperaba {expected} y se obtuvo {e}"
            )),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn ctx(list: &[(i64, u8)]) -> MemoryContext {
        let mut c = MemoryContext::default();
        c.attestations.insert(
            [1; 32],
            list.iter()
                .map(|&(valid_from, level)| Attestation {
                    valid_from,
                    expires_at: 1_000,
                    level,
                })
                .collect(),
        );
        c
    }

    /// D-25 (ADR-027): con varias vigentes cuenta la de `valid_from` mayor, sin importar
    /// el orden de la lista; si empatan, la de nivel más bajo; las no vigentes no cuentan.
    #[test]
    fn overlapping_attestations_pick_the_most_recent() {
        for list in [[(10, 1), (20, 2)], [(20, 2), (10, 1)]] {
            assert_eq!(ctx(&list).attestation(&[1; 32], 30).unwrap().level, 2);
            assert_eq!(ctx(&list).attestation(&[1; 32], 15).unwrap().level, 1);
        }
        for list in [[(10, 2), (20, 1)], [(20, 1), (10, 2)]] {
            assert_eq!(ctx(&list).attestation(&[1; 32], 30).unwrap().level, 1);
        }
        for list in [[(10, 3), (10, 1)], [(10, 1), (10, 3)]] {
            assert_eq!(ctx(&list).attestation(&[1; 32], 30).unwrap().level, 1);
        }
        assert!(ctx(&[(10, 3)]).attestation(&[1; 32], 5).is_none());
        assert!(ctx(&[(10, 3)]).attestation(&[1; 32], 1_000).is_none());
    }
}
