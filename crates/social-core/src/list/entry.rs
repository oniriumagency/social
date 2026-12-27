//! Envoltura de una entrada, identificador, firmas de las partes y confirmación.

use std::collections::BTreeMap;

use social_crypto::{Signature, VerifyingKey, sha256};

use super::fields::{CLASSES, ClassSpec, Fields, schema_err};
use super::{
    ACCOUNT_VALIDITY, EMERGENCY_RETIRED_AT, EPOCH, EPOCH_OVERLAP, Group, INVITE_PERIOD,
    INVITE_VALIDITY, LEVEL_VALIDITY, MARK,
};
use crate::hexfmt::decode_fixed;
use crate::{CoreError, ErrorCode, Event, Json};

/// Versión del formato de la lista.
pub const LIST_VERSION: i64 = 1;
/// Tamaño máximo de una entrada que no es un corte: 1 MiB.
pub const MAX_ENTRY_BYTES: usize = 1024 * 1024;
/// Tamaño máximo de un corte: 8 MiB.
pub const MAX_CUT_BYTES: usize = 8 * 1024 * 1024;
/// Máximo de testigos de un conjunto.
pub const MAX_WITNESSES: usize = 64;

const ENTRY_DOMAIN: &str = "social/list/v1";
const WITNESS_DOMAIN: &str = "social/witness/v1";
const INVITE_DOMAIN: &str = "social/invite/v1";
const DIGEST_DOMAIN: &str = "social/confirmed/v1";

const FIELDS: [&str; 7] = ["v", "id", "class", "body", "sigs", "proof", "confirmation"];

fn hash(parts: Vec<Json>) -> [u8; 32] {
    sha256(&Json::Array(parts).to_canonical_vec())
}

/// Identificador de una entrada: `SHA-256(JCS(["social/list/v1", class, body]))`.
pub(crate) fn entry_id(class: &str, body: &Json) -> [u8; 32] {
    hash(vec![ENTRY_DOMAIN.into(), class.into(), body.clone()])
}

/// Ámbito del código de cuenta de una época (`docs/06` §11.3).
pub(crate) fn account_scope(epoch: i64) -> String {
    format!("social/v1/acct/0/epoch/{epoch}")
}

/// Ámbito del código de una casilla de invitación (`docs/06` §11.3).
pub(crate) fn invite_scope(period: i64, slot: i64) -> String {
    format!("social/v1/invite/period/{period}/slot/{slot}")
}

/// Permiso de una invitación: lo que demuestra o firma quien invita, antes de conocer el
/// compromiso del invitado. `SHA-256(JCS(["social/invite/v1", invite_key, expires_at]))`.
#[must_use]
pub fn invite_grant_digest(invite_key: &[u8; 32], expires_at: i64) -> [u8; 32] {
    hash(vec![
        INVITE_DOMAIN.into(),
        hex::encode(invite_key).into(),
        Json::Int(expires_at),
    ])
}

/// Código de una invitación de la llave de arranque: `SHA-256(JCS(["social/invite/v1",
/// invite_key]))`. Depende solo de la llave de un solo uso: cada llave sirve una vez,
/// aunque se firme con varias fechas.
#[must_use]
pub fn invite_root_code(invite_key: &[u8; 32]) -> [u8; 32] {
    hash(vec![INVITE_DOMAIN.into(), hex::encode(invite_key).into()])
}

/// Lo que firma un testigo del conjunto `set` para confirmar la entrada `id`.
#[must_use]
pub fn witness_message(set: i64, id: &[u8; 32]) -> [u8; 32] {
    hash(vec![
        WITNESS_DOMAIN.into(),
        Json::Int(set),
        hex::encode(id).into(),
    ])
}

/// Huella de todo lo confirmado hasta un cambio de testigos: los identificadores
/// ordenados y sin repetir (ADR-030, punto 4).
#[must_use]
pub fn confirmed_digest(ids: &[[u8; 32]]) -> [u8; 32] {
    let mut ids = ids.to_vec();
    ids.sort_unstable();
    ids.dedup();
    hash(vec![
        DIGEST_DOMAIN.into(),
        Json::Array(ids.iter().map(|id| hex::encode(id).into()).collect()),
    ])
}

/// Estado que necesita la comprobación de una entrada.
pub trait ListContext {
    /// Llave pública de arranque que firma las primeras invitaciones (ADR-029).
    fn invite_root_key(&self) -> [u8; 32];
    /// Llave pública de emergencia, que solo nombra testigos (ADR-034).
    fn emergency_key(&self) -> [u8; 32];
    /// Testigos del conjunto `number`, si se conoce. Si conoce uno, conoce los anteriores.
    fn witness_set(&self, number: i64) -> Option<Vec<[u8; 32]>>;
}

/// Inscripción con una invitación de la llave de arranque.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnrollInviteRoot {
    /// Llave de un solo uso de la invitación.
    pub invite_key: [u8; 32],
    /// Vencimiento de la invitación.
    pub invite_expires_at: i64,
    /// Código del método: impide usar dos veces la invitación.
    pub code: [u8; 32],
    /// Compromiso de identidad del invitado.
    pub commitment: [u8; 32],
    /// Hora fija desde la que vale.
    pub valid_from: i64,
}

/// Inscripción con una invitación anónima de otro miembro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnrollInvite {
    /// Sistema de pruebas.
    pub proof_system: i64,
    /// Llave de un solo uso de la invitación.
    pub invite_key: [u8; 32],
    /// Vencimiento de la invitación.
    pub invite_expires_at: i64,
    /// Periodo de 30 días de la casilla.
    pub period: i64,
    /// Casilla usada, de 0 a 9.
    pub slot: i64,
    /// Corte del grupo de quien invita.
    pub cut: [u8; 32],
    /// Código de la casilla.
    pub code: [u8; 32],
    /// Compromiso de identidad del invitado.
    pub commitment: [u8; 32],
    /// Hora fija desde la que vale.
    pub valid_from: i64,
}

/// Corte: lista de los compromisos vigentes de un grupo en un instante.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cut {
    /// Grupo.
    pub group: Group,
    /// Número, desde 1.
    pub number: i64,
    /// Hora fija que declara.
    pub as_of: i64,
    /// Identificador del corte anterior.
    pub prev: Option<[u8; 32]>,
    /// Raíz del árbol. La comprueba `services/registry`.
    pub root: [u8; 32],
    /// Compromisos, en orden y sin repetir.
    pub commitments: Vec<[u8; 32]>,
}

/// Alta o renovación de una cuenta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// Sistema de pruebas.
    pub proof_system: i64,
    /// Llave raíz de la cuenta.
    pub account: [u8; 32],
    /// Nivel demostrado.
    pub level: u8,
    /// Época del código.
    pub epoch: i64,
    /// Hora fija desde la que vale.
    pub valid_from: i64,
    /// Fin del nivel 2 o 3; después cuenta como nivel 1.
    pub level_until: Option<i64>,
    /// Fin de la entrada.
    pub valid_until: i64,
    /// Corte usado.
    pub cut: [u8; 32],
    /// Código de cuenta de la época.
    pub code: [u8; 32],
}

/// Cambio de llave raíz.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rotate {
    /// Llave que se retira.
    pub account: [u8; 32],
    /// Llave nueva.
    pub new_account: [u8; 32],
    /// `created_at` del evento `account.rotate`.
    pub created_at: i64,
    /// Instante en que surte efecto.
    pub effective_at: i64,
}

/// Cancelación de un cambio de llave pendiente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RotateCancel {
    /// Llave que cancela: la que se iba a retirar.
    pub account: [u8; 32],
    /// Identificador de la entrada `rotate`.
    pub rotate: [u8; 32],
    /// Hora fija en la que llegó a los testigos.
    pub at: i64,
}

/// Cambio del conjunto de testigos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WitnessSet {
    /// Número del conjunto nuevo.
    pub number: i64,
    /// Llaves del conjunto nuevo.
    pub witnesses: Vec<[u8; 32]>,
    /// Entradas confirmadas hasta el cambio.
    pub confirmed_count: i64,
    /// [`confirmed_digest`] de esas entradas.
    pub confirmed_digest: [u8; 32],
}

/// Cuerpo de una entrada.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Body {
    /// `enroll.invite_root`.
    EnrollInviteRoot(EnrollInviteRoot),
    /// `enroll.invite`.
    EnrollInvite(EnrollInvite),
    /// `cut`.
    Cut(Cut),
    /// `account`.
    Account(Account),
    /// `rotate`.
    Rotate(Rotate),
    /// `rotate.cancel`.
    RotateCancel(RotateCancel),
    /// `witness_set`.
    WitnessSet(WitnessSet),
    /// `witness_set.emergency`. Vale sin confirmación: la firma la llave de emergencia.
    EmergencyWitnessSet(WitnessSet),
}

/// Firmas de los testigos que confirman una entrada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Confirmation {
    /// Número del conjunto que firma.
    pub set: i64,
    /// Testigo y firma, ordenados por testigo y sin repetir.
    pub signatures: Vec<([u8; 32], [u8; 64])>,
}

/// Lo que debe demostrar la prueba de una entrada, contra la raíz del corte `cut`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProofStatement {
    /// Sistema de pruebas.
    pub proof_system: i64,
    /// Corte cuya raíz se usa.
    pub cut: [u8; 32],
    /// Grupo que debe tener ese corte.
    pub group: Group,
    /// Ámbito: con la misma identidad y el mismo ámbito sale el mismo código.
    pub scope: String,
    /// Código que publica la prueba.
    pub code: [u8; 32],
    /// Mensaje ligado a la prueba.
    pub signal: [u8; 32],
}

/// Entrada de la lista, con su forma y sus firmas comprobadas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    id: [u8; 32],
    class: &'static str,
    body: Body,
    proof: Option<Vec<u8>>,
    confirmation: Option<Confirmation>,
}

impl Entry {
    /// Identificador: `SHA-256(JCS(["social/list/v1", class, body]))`. No incluye la
    /// prueba ni las firmas.
    #[must_use]
    pub const fn id(&self) -> &[u8; 32] {
        &self.id
    }

    /// Clase.
    #[must_use]
    pub const fn class(&self) -> &'static str {
        self.class
    }

    /// Cuerpo.
    #[must_use]
    pub const fn body(&self) -> &Body {
        &self.body
    }

    /// Bytes de la prueba, si la entrada la lleva. Un nodo puede guardar la entrada sin
    /// ella cuando ya está confirmada.
    #[must_use]
    pub fn proof(&self) -> Option<&[u8]> {
        self.proof.as_deref()
    }

    /// Confirmación, ya comprobada contra su conjunto de testigos. Sin ella la entrada no
    /// da nivel.
    #[must_use]
    pub const fn confirmation(&self) -> Option<&Confirmation> {
        self.confirmation.as_ref()
    }

    /// Lo que debe demostrar la prueba, en las clases que la llevan.
    #[must_use]
    pub fn proof_statement(&self) -> Option<ProofStatement> {
        match &self.body {
            Body::Account(a) => Some(ProofStatement {
                proof_system: a.proof_system,
                cut: a.cut,
                group: Group::for_level(a.level)?,
                scope: account_scope(a.epoch),
                code: a.code,
                signal: self.id,
            }),
            Body::EnrollInvite(e) => Some(ProofStatement {
                proof_system: e.proof_system,
                cut: e.cut,
                group: Group::Inviters,
                scope: invite_scope(e.period, e.slot),
                code: e.code,
                signal: invite_grant_digest(&e.invite_key, e.invite_expires_at),
            }),
            _ => None,
        }
    }
}

/// Comprueba una entrada recibida, en este orden: tamaño, JSON canónico, envoltura,
/// cuerpo, identificador, firmas de las partes y, si la lleva, confirmación.
///
/// No comprueba la prueba, la hora de llegada ni la relación con otras entradas.
///
/// # Errors
/// El [`CoreError`] de la primera regla que falle, con su código estable.
pub fn check_entry(bytes: &[u8], ctx: &dyn ListContext) -> Result<Entry, CoreError> {
    let too_large = |max: usize| {
        CoreError::new(
            ErrorCode::EntryTooLarge,
            format!("el máximo es {max} bytes"),
        )
    };
    if bytes.len() > MAX_CUT_BYTES {
        return Err(too_large(MAX_CUT_BYTES));
    }
    let value = Json::parse(bytes)?;
    if value.to_canonical_vec() != bytes {
        return Err(CoreError::new(
            ErrorCode::JsonNotCanonical,
            "los bytes no son la forma canónica JCS de la entrada",
        ));
    }
    let obj = value
        .as_object()
        .ok_or_else(|| schema_err("entrada", "debe ser un objeto"))?;
    if let Some(extra) = obj.keys().find(|k| !FIELDS.contains(&k.as_str())) {
        return Err(CoreError::new(ErrorCode::UnknownField, extra.clone()));
    }
    let field = |name: &str| obj.get(name).ok_or_else(|| schema_err(name, "falta"));
    let string = |name: &str| {
        field(name)?
            .as_str()
            .ok_or_else(|| schema_err(name, "debe ser una cadena"))
    };

    if field("v")?.as_int() != Some(LIST_VERSION) {
        return Err(CoreError::new(ErrorCode::VersionUnsupported, "v"));
    }
    let class = string("class")?;
    let spec = CLASSES
        .iter()
        .find(|c| c.class == class)
        .ok_or_else(|| schema_err("class", "clase desconocida"))?;
    if spec.class != "cut" && bytes.len() > MAX_ENTRY_BYTES {
        return Err(too_large(MAX_ENTRY_BYTES));
    }
    let id = decode_fixed::<32>(string("id")?, "id")?;
    let sigs = parse_sigs(spec, field("sigs")?)?;
    let proof = obj.get("proof").map(|v| parse_proof(spec, v)).transpose()?;
    let confirmation = obj
        .get("confirmation")
        .map(|v| parse_confirmation(spec, v))
        .transpose()?;
    let body_json = field("body")?
        .as_object()
        .ok_or_else(|| schema_err("body", "debe ser un objeto"))?;
    let body = parse_body(spec, body_json)?;

    if entry_id(spec.class, &Json::Object(body_json.clone())) != id {
        return Err(CoreError::new(
            ErrorCode::IdMismatch,
            "id distinto del calculado",
        ));
    }
    check_sigs(&body, &id, &sigs, ctx)?;
    if let Some(c) = &confirmation {
        check_confirmation(&body, &id, c, ctx)?;
    }
    Ok(Entry {
        id,
        class: spec.class,
        body,
        proof,
        confirmation,
    })
}

fn parse_sigs(spec: &ClassSpec, value: &Json) -> Result<Vec<[u8; 64]>, CoreError> {
    value
        .as_array()
        .filter(|a| a.len() == spec.signers.len())
        .ok_or_else(|| schema_err("sigs", "número de firmas distinto del de la clase"))?
        .iter()
        .map(|s| {
            decode_fixed::<64>(
                s.as_str()
                    .ok_or_else(|| schema_err("sigs", "debe contener cadenas"))?,
                "sigs",
            )
        })
        .collect()
}

fn parse_proof(spec: &ClassSpec, value: &Json) -> Result<Vec<u8>, CoreError> {
    if !spec.proof {
        return Err(CoreError::new(ErrorCode::UnknownField, "proof"));
    }
    let text = value
        .as_str()
        .filter(|s| !s.is_empty() && !s.bytes().any(|b| b.is_ascii_uppercase()))
        .ok_or_else(|| schema_err("proof", "debe ser hexadecimal en minúsculas"))?;
    hex::decode(text).map_err(|_| schema_err("proof", "debe ser hexadecimal en minúsculas"))
}

fn parse_confirmation(spec: &ClassSpec, value: &Json) -> Result<Confirmation, CoreError> {
    if !spec.witnessed {
        return Err(CoreError::new(ErrorCode::UnknownField, "confirmation"));
    }
    let err = |msg: &str| schema_err("confirmation", msg);
    let obj = value.as_object().ok_or_else(|| err("debe ser un objeto"))?;
    if let Some(extra) = obj.keys().find(|k| *k != "set" && *k != "signatures") {
        return Err(CoreError::new(
            ErrorCode::UnknownField,
            format!("confirmation.{extra}"),
        ));
    }
    let set = obj
        .get("set")
        .and_then(Json::as_int)
        .filter(|n| *n >= 1)
        .ok_or_else(|| err("set debe ser un entero desde 1"))?;
    let signatures = obj
        .get("signatures")
        .and_then(Json::as_array)
        .filter(|a| (1..=MAX_WITNESSES).contains(&a.len()))
        .ok_or_else(|| err("signatures debe tener de 1 a 64 firmas"))?
        .iter()
        .map(|pair| {
            let pair = pair
                .as_array()
                .filter(|p| p.len() == 2)
                .ok_or_else(|| err("cada firma es [testigo, firma]"))?;
            let (Some(witness), Some(sig)) = (pair[0].as_str(), pair[1].as_str()) else {
                return Err(err("cada firma es [testigo, firma]"));
            };
            Ok((
                decode_fixed::<32>(witness, "confirmation.signatures")?,
                decode_fixed::<64>(sig, "confirmation.signatures")?,
            ))
        })
        .collect::<Result<Vec<_>, CoreError>>()?;
    if signatures.windows(2).any(|w| w[0].0 >= w[1].0) {
        return Err(err("los testigos van en orden y sin repetir"));
    }
    Ok(Confirmation { set, signatures })
}

fn window(msg: &str) -> CoreError {
    CoreError::new(ErrorCode::EntryWindow, msg)
}

/// Una inscripción vale desde la primera o la segunda hora fija después de llegar, y
/// llega antes de que venza la invitación.
fn check_invite_expiry(valid_from: i64, expires_at: i64) -> Result<(), CoreError> {
    if valid_from > expires_at.saturating_add(2 * MARK) {
        return Err(window("valid_from: la invitación ya había vencido"));
    }
    Ok(())
}

fn parse_body(spec: &ClassSpec, body: &BTreeMap<String, Json>) -> Result<Body, CoreError> {
    let f = Fields::check(spec, body)?;
    match spec.class {
        "enroll.invite_root" => {
            let e = EnrollInviteRoot {
                invite_key: f.bytes("invite_key")?,
                invite_expires_at: f.int("invite_expires_at")?,
                code: f.bytes("code")?,
                commitment: f.bytes("commitment")?,
                valid_from: f.int("valid_from")?,
            };
            if e.code != invite_root_code(&e.invite_key) {
                return Err(schema_err("code", "no corresponde a invite_key"));
            }
            check_invite_expiry(e.valid_from, e.invite_expires_at)?;
            Ok(Body::EnrollInviteRoot(e))
        }
        "enroll.invite" => {
            let e = EnrollInvite {
                proof_system: f.int("proof_system")?,
                invite_key: f.bytes("invite_key")?,
                invite_expires_at: f.int("invite_expires_at")?,
                period: f.int("period")?,
                slot: f.int("slot")?,
                cut: f.bytes("cut")?,
                code: f.bytes("code")?,
                commitment: f.bytes("commitment")?,
                valid_from: f.int("valid_from")?,
            };
            let start = e.period.saturating_mul(INVITE_PERIOD);
            let last = start.saturating_add(INVITE_PERIOD + INVITE_VALIDITY);
            if e.invite_expires_at <= start || e.invite_expires_at > last {
                return Err(window("invite_expires_at: no corresponde al periodo"));
            }
            if e.valid_from <= start {
                return Err(window("valid_from: anterior al periodo"));
            }
            check_invite_expiry(e.valid_from, e.invite_expires_at)?;
            Ok(Body::EnrollInvite(e))
        }
        "cut" => {
            let c = Cut {
                group: f.group("group")?,
                number: f.int("number")?,
                as_of: f.int("as_of")?,
                prev: f.opt_bytes("prev")?,
                root: f.bytes("root")?,
                commitments: f.list("commitments")?,
            };
            if c.prev.is_none() != (c.number == 1) {
                return Err(schema_err("prev", "falta solo en el corte número 1"));
            }
            Ok(Body::Cut(c))
        }
        "account" => {
            let level = u8::try_from(f.int("level")?)
                .map_err(|_| schema_err("level", "fuera de los valores admitidos"))?;
            let a = Account {
                proof_system: f.int("proof_system")?,
                account: f.bytes("account")?,
                level,
                epoch: f.int("epoch")?,
                valid_from: f.int("valid_from")?,
                level_until: f.opt_int("level_until")?,
                valid_until: f.int("valid_until")?,
                cut: f.bytes("cut")?,
                code: f.bytes("code")?,
            };
            check_account_window(&a)?;
            Ok(Body::Account(a))
        }
        "rotate" => parse_rotate(f.get("event")?).map(Body::Rotate),
        "rotate.cancel" => Ok(Body::RotateCancel(RotateCancel {
            account: f.bytes("account")?,
            rotate: f.bytes("rotate")?,
            at: f.int("at")?,
        })),
        "witness_set" => parse_witness_set(&f).map(Body::WitnessSet),
        "witness_set.emergency" => parse_witness_set(&f).map(Body::EmergencyWitnessSet),
        _ => Err(schema_err("class", "clase desconocida")),
    }
}

fn parse_witness_set(f: &Fields<'_>) -> Result<WitnessSet, CoreError> {
    Ok(WitnessSet {
        number: f.int("number")?,
        witnesses: f.list("witnesses")?,
        confirmed_count: f.int("confirmed_count")?,
        confirmed_digest: f.bytes("confirmed_digest")?,
    })
}

/// Los plazos son exactos: una fecha elegida por el cliente serviría para distinguirlo.
fn check_account_window(a: &Account) -> Result<(), CoreError> {
    let start = a.epoch.saturating_mul(EPOCH);
    let end = start.saturating_add(EPOCH);
    if a.valid_from < start.saturating_sub(EPOCH_OVERLAP) || a.valid_from >= end {
        return Err(window("valid_from: fuera de la época"));
    }
    if a.valid_until != a.valid_from.saturating_add(ACCOUNT_VALIDITY).min(end) {
        return Err(window("valid_until: plazo distinto del fijado"));
    }
    let level_until = (a.level > 1).then(|| {
        a.valid_from
            .saturating_add(LEVEL_VALIDITY)
            .min(a.valid_until)
    });
    if a.level_until != level_until {
        return Err(window("level_until: plazo distinto del fijado"));
    }
    Ok(())
}

fn parse_rotate(event: &Json) -> Result<Rotate, CoreError> {
    let event = Event::parse_unverified(&event.to_canonical_vec())?;
    if event.kind() != "account.rotate" {
        return Err(schema_err("event", "debe ser un account.rotate"));
    }
    crate::kinds::check_content(event.kind(), event.created_at(), event.content())?;
    event.verify()?;
    if event.signer() != event.account() {
        // La rotación autorizada por el registro queda cerrada hasta D-21 (ADR-030).
        return Err(CoreError::new(
            ErrorCode::SignerRole,
            "event: solo lo firma la llave que se retira",
        ));
    }
    let new_account = event
        .content()
        .get("new_account")
        .and_then(Json::as_str)
        .ok_or_else(|| schema_err("event.new_account", "falta"))
        .and_then(|s| decode_fixed::<32>(s, "event.new_account"))?;
    if new_account == *event.account() {
        return Err(schema_err("event.new_account", "debe ser otra llave"));
    }
    let effective_at = event
        .content()
        .get("effective_at")
        .and_then(Json::as_int)
        .ok_or_else(|| schema_err("event.effective_at", "falta"))?;
    Ok(Rotate {
        account: *event.account(),
        new_account,
        created_at: event.created_at(),
        effective_at,
    })
}

fn verify(key: &[u8; 32], message: &[u8; 32], sig: &[u8; 64], who: &str) -> Result<(), CoreError> {
    VerifyingKey::from_bytes(key)
        .map_err(|_| CoreError::new(ErrorCode::PublicKeyInvalid, who))?
        .verify_strict(message, &Signature::from_bytes(*sig))
        .map_err(|_| CoreError::new(ErrorCode::SigInvalid, who))
}

fn check_sigs(
    body: &Body,
    id: &[u8; 32],
    sigs: &[[u8; 64]],
    ctx: &dyn ListContext,
) -> Result<(), CoreError> {
    let sig = |i: usize| {
        sigs.get(i)
            .ok_or_else(|| schema_err("sigs", "falta una firma"))
    };
    match body {
        Body::EnrollInviteRoot(e) => {
            verify(&e.invite_key, id, sig(0)?, "sigs[0]: invite_key")?;
            verify(
                &ctx.invite_root_key(),
                &invite_grant_digest(&e.invite_key, e.invite_expires_at),
                sig(1)?,
                "sigs[1]: llave de arranque",
            )
        }
        Body::EnrollInvite(e) => verify(&e.invite_key, id, sig(0)?, "sigs[0]: invite_key"),
        Body::Account(a) => verify(&a.account, id, sig(0)?, "sigs[0]: account"),
        Body::Rotate(r) => verify(&r.new_account, id, sig(0)?, "sigs[0]: new_account"),
        Body::RotateCancel(c) => verify(&c.account, id, sig(0)?, "sigs[0]: account"),
        Body::EmergencyWitnessSet(w) => {
            verify(
                &ctx.emergency_key(),
                id,
                sig(0)?,
                "sigs[0]: llave de emergencia",
            )?;
            check_emergency_allowed(w.number, ctx)
        }
        Body::Cut(_) | Body::WitnessSet(_) => Ok(()),
    }
}

/// La llave de emergencia vale si ningún conjunto **anterior** a `number` tuvo cuatro
/// testigos. El que sustituye sí puede tenerlos: si no, quien robe el equipo del testigo la
/// anularía nombrando cuatro llaves suyas (ADR-034).
fn check_emergency_allowed(number: i64, ctx: &dyn ListContext) -> Result<(), CoreError> {
    let mut previous = number - 1;
    let mut set = ctx.witness_set(previous).ok_or_else(|| {
        CoreError::new(
            ErrorCode::WitnessSetUnknown,
            format!("conjunto de testigos {previous} desconocido"),
        )
    })?;
    loop {
        if set.len() >= EMERGENCY_RETIRED_AT {
            return Err(CoreError::new(
                ErrorCode::WitnessSetSuccessor,
                "la llave de emergencia ya no vale: hubo cuatro testigos",
            ));
        }
        previous -= 1;
        match ctx.witness_set(previous) {
            Some(older) => set = older,
            None => return Ok(()),
        }
    }
}

fn check_confirmation(
    body: &Body,
    id: &[u8; 32],
    c: &Confirmation,
    ctx: &dyn ListContext,
) -> Result<(), CoreError> {
    if let Body::WitnessSet(w) = body
        && c.set != w.number - 1
    {
        return Err(CoreError::new(
            ErrorCode::WitnessSetUnknown,
            "un cambio de testigos lo confirma el conjunto anterior",
        ));
    }
    let set = ctx.witness_set(c.set).ok_or_else(|| {
        CoreError::new(
            ErrorCode::WitnessSetUnknown,
            format!("conjunto de testigos {} desconocido", c.set),
        )
    })?;
    let message = witness_message(c.set, id);
    for (witness, sig) in &c.signatures {
        if !set.contains(witness) {
            return Err(CoreError::new(
                ErrorCode::WitnessQuorum,
                "firma de una llave que no es testigo de ese conjunto",
            ));
        }
        verify(witness, &message, sig, "confirmation: testigo")?;
    }
    // Más de dos tercios. Las firmas ya son de testigos distintos.
    if c.signatures.len() * 3 <= set.len() * 2 {
        return Err(CoreError::new(
            ErrorCode::WitnessQuorum,
            "faltan firmas de testigos",
        ));
    }
    Ok(())
}
