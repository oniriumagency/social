//! Alta y renovación de una cuenta en la lista pública, desde el dispositivo (`docs/06` §11,
//! ADR-043).
//!
//! El secreto de identidad sale del secreto de la cuenta y no abandona este módulo: fuera
//! solo se ven el compromiso, el código y la prueba.

use social_crypto::{MembershipIdentity, SecretKey32, hkdf_sha256, verify_membership};

use crate::account::{AccountError, AccountSecret, to_key};
use crate::hexfmt::encode_key;
use crate::list::{
    ACCOUNT_VALIDITY, Account, Body, CUT_MAX_AGE, Cut, EPOCH, EPOCH_OVERLAP, Entry, Group,
    LEVEL_VALIDITY, LIST_VERSION, ListContext, PROOF_SYSTEM_1, account_scope, check_account_cut,
    check_entry, entry_id, next_mark,
};
use crate::{CoreError, ErrorCode, Json};

/// Etiqueta de derivación. Cambiarla dejaría a todos fuera de la lista.
const IDENTITY_INFO: &[u8] = b"social/v1/semaphore-identity";

/// Lo que puede tardar una entrada en llegar a los testigos: 10 minutos. Si la hora fija está
/// más cerca, se usa la siguiente, que también se admite.
const DELIVERY: i64 = 600;

impl AccountSecret {
    /// Identidad anónima de la persona. Es siempre la misma para la misma frase.
    ///
    /// # Errors
    /// No puede fallar: la longitud pedida a la derivación es fija.
    pub fn membership(&self) -> Result<MembershipIdentity, AccountError> {
        let secret: SecretKey32 = to_key(&hkdf_sha256(self.expose(), None, IDENTITY_INFO, 32)?)?;
        Ok(MembershipIdentity::new(secret))
    }

    /// Entrada `account` que da de alta o renueva esta cuenta con el nivel del corte `cut`,
    /// en sus bytes canónicos y sin confirmar.
    ///
    /// `now` es la hora actual y `last_epoch`, la época de la última entrada confirmada de
    /// esta cuenta, si se conoce.
    ///
    /// El corte viene de un nodo cualquiera. Uno inventado, con la persona y 19 compromisos
    /// falsos, la delataría al usarlo: por eso se exige la firma de los testigos antes de
    /// hacer la prueba.
    ///
    /// # Errors
    /// Los de [`check_entry`] y [`check_account_cut`] sobre el corte; `E_CRYPTO_NOT_A_MEMBER`
    /// si la persona no está en él; o `E_CRYPTO_PROOF`.
    pub fn account_entry(
        &self,
        ctx: &dyn ListContext,
        cut: &[u8],
        now: i64,
        last_epoch: Option<i64>,
    ) -> Result<Vec<u8>, AccountError> {
        let (cut_id, cut) = confirmed_cut(cut, ctx)?;
        // No basta con que el nodo diga que es el último: tiene que ser reciente.
        check_account_cut(&cut, cut.group, false, now)?;
        let level = (1..=3)
            .find(|level| Group::for_level(*level) == Some(cut.group))
            .ok_or_else(|| CoreError::new(ErrorCode::CutGroup, "no es el grupo de un nivel"))?;
        let valid_from = next_mark(now.saturating_add(DELIVERY));
        let epoch = entry_epoch(valid_from, last_epoch);
        let scope = account_scope(epoch);
        let identity = self.membership()?;

        let valid_until = valid_from
            .saturating_add(ACCOUNT_VALIDITY)
            .min(epoch.saturating_add(1).saturating_mul(EPOCH));
        let mut body = vec![
            ("proof_system", Json::Int(PROOF_SYSTEM_1)),
            ("account", encode_key(&self.account()?).into()),
            ("level", Json::Int(level.into())),
            ("epoch", Json::Int(epoch)),
            ("valid_from", Json::Int(valid_from)),
            ("valid_until", Json::Int(valid_until)),
            ("cut", encode_key(&cut_id).into()),
            ("code", encode_key(&identity.code(scope.as_bytes())).into()),
        ];
        if level > 1 {
            let until = valid_from.saturating_add(LEVEL_VALIDITY).min(valid_until);
            body.push(("level_until", Json::Int(until)));
        }
        let body = object(body);
        let id = entry_id("account", &body);
        let made = identity.prove(&cut.commitments, scope.as_bytes(), &id)?;
        // Una prueba mal hecha gastaría el envío y se puede saber ya. También descarta un
        // corte cuya raíz no sale de sus compromisos.
        if !verify_membership(&cut.root, scope.as_bytes(), &made.code, &id, &made.proof) {
            return Err(social_crypto::CryptoError::ProofFailure.into());
        }
        let signature = self.sign_entry(&id)?;
        let entry = object(vec![
            ("v", Json::Int(LIST_VERSION)),
            ("id", encode_key(&id).into()),
            ("class", "account".into()),
            ("body", body),
            ("sigs", Json::Array(vec![hex::encode(signature).into()])),
            ("proof", hex::encode(&made.proof).into()),
        ])
        .to_canonical_vec();
        // Lo mismo que hará el nodo: nada mal formado sale de aquí.
        check_entry(&entry, ctx)?;
        Ok(entry)
    }
}

/// Comprueba el corte que ofrece un nodo como el último de `group`, antes de mirar si la
/// persona está en él. Devuelve su número, que la app guarda: `seen` es el más alto que ha
/// visto de ese grupo, y no admite uno anterior.
///
/// # Errors
/// Los de [`check_entry`]; `E_WITNESS_QUORUM` si no está confirmado; `E_CUT_GROUP` si es de
/// otro grupo; `E_CUT_STALE` si tiene más de 24 horas o es anterior a uno ya visto.
pub fn check_offered_cut(
    cut: &[u8],
    group: Group,
    ctx: &dyn ListContext,
    now: i64,
    seen: Option<i64>,
) -> Result<i64, CoreError> {
    let (_, cut) = confirmed_cut(cut, ctx)?;
    if cut.group != group {
        return Err(CoreError::new(ErrorCode::CutGroup, "es de otro grupo"));
    }
    let old = cut.as_of < now.saturating_sub(CUT_MAX_AGE);
    if old || seen.is_some_and(|seen| cut.number < seen) {
        return Err(CoreError::new(ErrorCode::CutStale, "el corte es viejo"));
    }
    Ok(cut.number)
}

/// Comprueba que `answer` es la entrada `sent`, confirmada por los testigos.
///
/// # Errors
/// Los de [`check_entry`]; `E_ID_MISMATCH` si es otra entrada; `E_WITNESS_QUORUM` si no está
/// confirmada.
pub fn check_confirmed_account(
    sent: &[u8],
    answer: &[u8],
    ctx: &dyn ListContext,
) -> Result<Account, CoreError> {
    let (sent, answer) = (check_entry(sent, ctx)?, check_entry(answer, ctx)?);
    if sent.id() != answer.id() {
        return Err(CoreError::new(ErrorCode::IdMismatch, "es otra entrada"));
    }
    confirmed(&answer)?;
    match answer.body() {
        Body::Account(account) => Ok(account.clone()),
        _ => Err(CoreError::new(ErrorCode::Schema, "no es una cuenta")),
    }
}

fn confirmed(entry: &Entry) -> Result<(), CoreError> {
    match entry.confirmation() {
        Some(_) => Ok(()),
        None => Err(CoreError::new(ErrorCode::WitnessQuorum, "sin confirmar")),
    }
}

fn confirmed_cut(bytes: &[u8], ctx: &dyn ListContext) -> Result<([u8; 32], Cut), CoreError> {
    let entry = check_entry(bytes, ctx)?;
    confirmed(&entry)?;
    let Body::Cut(cut) = entry.body() else {
        return Err(CoreError::new(ErrorCode::Schema, "no es un corte"));
    };
    Ok((*entry.id(), cut.clone()))
}

/// Época del código. En los 30 días finales se pasa a la siguiente, pero solo si la cuenta ya
/// tiene el código de la actual: sin él, los testigos la rechazan (`docs/06` §11.4, punto 5).
fn entry_epoch(valid_from: i64, last_epoch: Option<i64>) -> i64 {
    let current = valid_from.div_euclid(EPOCH);
    let next = current.saturating_add(1);
    let overlap = valid_from >= next.saturating_mul(EPOCH).saturating_sub(EPOCH_OVERLAP);
    if overlap && last_epoch.is_some_and(|last| last >= current) {
        next
    } else {
        current
    }
}

fn object(pairs: Vec<(&str, Json)>) -> Json {
    Json::Object(pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}
