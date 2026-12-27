//! Inscripción con una invitación, alta y renovación de una cuenta en la lista pública, e
//! invitar a otros, desde el dispositivo (`docs/06` §11, ADR-043 y ADR-045).
//!
//! El secreto de identidad sale del secreto de la cuenta y no abandona este módulo: fuera
//! solo se ven el compromiso, el código y la prueba.

use social_crypto::{MembershipIdentity, SecretKey32, hkdf_sha256, verify_membership};

use crate::account::{AccountError, AccountSecret, to_key};
use crate::hexfmt::encode_key;
use crate::invite::{Grant, Invite, InviteCode, Offer};
use crate::list::{
    ACCOUNT_VALIDITY, Account, Body, CUT_MAX_AGE, CUT_REFRESH, Cut, EPOCH, EPOCH_OVERLAP, Entry,
    Group, INVITE_PERIOD, INVITE_SLOTS, INVITE_VALIDITY, LEVEL_VALIDITY, LIST_VERSION, ListContext,
    MARK, PROOF_SYSTEM_1, account_scope, check_account_cut, check_entry, entry_id,
    invite_grant_digest, invite_root_code, invite_scope, last_mark, next_mark,
};
use crate::{CoreError, ErrorCode, Json};

/// Etiqueta de derivación. Cambiarla dejaría a todos fuera de la lista.
const IDENTITY_INFO: &[u8] = b"social/v1/semaphore-identity";

/// Lo que puede tardar una entrada en llegar a los testigos: 10 minutos. Si la hora fija está
/// más cerca, se usa la siguiente, que también se admite.
const DELIVERY: i64 = 600;

/// Inscripciones nuevas que tiene que haber en el grupo, contando la propia, para que el alta
/// de una cuenta no señale a quien se acaba de inscribir (`docs/05` §8).
const COMPANY: usize = 5;

/// Lo que tarda como mucho en servir la cuenta desde la inscripción: 24 horas.
const ACCOUNT_WAIT: i64 = 86_400;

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
        let valid_from = first_mark(now);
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

    /// Invitación anónima de esta persona, con la casilla `slot` (de 0 a 9) del periodo de
    /// 30 días en que cae `now`. `cut` es el último corte de quienes invitan. Con `share`, el
    /// paquete dice cuál es esta cuenta.
    ///
    /// Repetir la casilla da una invitación con el mismo código en la lista: de las dos, solo
    /// sirve la que se use primero.
    ///
    /// # Errors
    /// Los de [`check_entry`] y [`check_account_cut`] sobre el corte; `E_LIMIT_EXCEEDED` si no
    /// existe esa casilla; `E_CRYPTO_NOT_A_MEMBER` si la persona no puede invitar; o
    /// `E_CRYPTO_PROOF`.
    pub fn offer_invite(
        &self,
        ctx: &dyn ListContext,
        cut: &[u8],
        now: i64,
        slot: i64,
        share: bool,
    ) -> Result<Offer, AccountError> {
        if !(0..INVITE_SLOTS).contains(&slot) {
            return Err(CoreError::new(ErrorCode::LimitExceeded, "no hay más casillas").into());
        }
        // Como en el alta: un corte inventado delataría a quien lo use.
        let (cut_id, cut) = confirmed_cut(cut, ctx)?;
        check_account_cut(&cut, Group::Inviters, false, now)?;
        let code = InviteCode::generate()?;
        let expires_at = now.saturating_add(INVITE_VALIDITY);
        let digest = invite_grant_digest(&code.invite_key()?, expires_at);
        let period = now.div_euclid(INVITE_PERIOD);
        let scope = invite_scope(period, slot);
        let made = self
            .membership()?
            .prove(&cut.commitments, scope.as_bytes(), &digest)?;
        if !verify_membership(
            &cut.root,
            scope.as_bytes(),
            &made.code,
            &digest,
            &made.proof,
        ) {
            return Err(social_crypto::CryptoError::ProofFailure.into());
        }
        let invite = Invite {
            expires_at,
            from: if share { Some(self.account()?) } else { None },
            grant: Grant::Member {
                period,
                slot,
                cut: cut_id,
                code: made.code,
                proof: made.proof,
            },
        };
        let parcel = invite.seal(&code)?;
        Ok(Offer {
            code,
            parcel,
            expires_at,
        })
    }

    /// Entrada que inscribe a esta persona con la invitación `invite`, abierta con `code`, en
    /// sus bytes canónicos y sin confirmar.
    ///
    /// La prueba de quien invita no se comprueba aquí, porque hace falta el corte con que se
    /// hizo: la comprueban los testigos.
    ///
    /// # Errors
    /// `E_ENTRY_WINDOW` si la invitación venció; los de
    /// [`check_entry`] si la firma no es de la llave de arranque.
    pub fn enroll_entry(
        &self,
        ctx: &dyn ListContext,
        code: &InviteCode,
        invite: &Invite,
        now: i64,
    ) -> Result<Vec<u8>, AccountError> {
        if now >= invite.expires_at {
            return Err(CoreError::new(ErrorCode::EntryWindow, "la invitación venció").into());
        }
        let key = code.invite_key()?;
        let valid_from = first_mark(now);
        let mut body = vec![
            ("invite_key", encode_key(&key).into()),
            ("invite_expires_at", Json::Int(invite.expires_at)),
            (
                "commitment",
                encode_key(&self.membership()?.commitment()).into(),
            ),
            ("valid_from", Json::Int(valid_from)),
        ];
        let class = match &invite.grant {
            Grant::Root(_) => {
                body.push(("code", encode_key(&invite_root_code(&key)).into()));
                "enroll.invite_root"
            }
            Grant::Member {
                period,
                slot,
                cut,
                code,
                ..
            } => {
                body.push(("proof_system", Json::Int(PROOF_SYSTEM_1)));
                body.push(("period", Json::Int(*period)));
                body.push(("slot", Json::Int(*slot)));
                body.push(("cut", encode_key(cut).into()));
                body.push(("code", encode_key(code).into()));
                "enroll.invite"
            }
        };
        let body = object(body);
        let id = entry_id(class, &body);
        let mut sigs = vec![hex::encode(code.key()?.sign(&id).to_bytes()).into()];
        let mut entry = vec![
            ("v", Json::Int(LIST_VERSION)),
            ("id", encode_key(&id).into()),
            ("class", class.into()),
            ("body", body),
        ];
        match &invite.grant {
            Grant::Root(signature) => sigs.push(hex::encode(signature).into()),
            Grant::Member { proof, .. } => entry.push(("proof", hex::encode(proof).into())),
        }
        entry.push(("sigs", Json::Array(sigs)));
        let entry = object(entry).to_canonical_vec();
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
    match same_confirmed(sent, answer, ctx)?.body() {
        Body::Account(account) => Ok(account.clone()),
        _ => Err(CoreError::new(ErrorCode::Schema, "no es una cuenta")),
    }
}

/// Comprueba que `answer` es la inscripción `sent`, confirmada por los testigos.
///
/// # Errors
/// Los mismos que [`check_confirmed_account`].
pub fn check_confirmed_enrollment(
    sent: &[u8],
    answer: &[u8],
    ctx: &dyn ListContext,
) -> Result<(), CoreError> {
    match same_confirmed(sent, answer, ctx)?.body() {
        Body::EnrollInviteRoot(_) | Body::EnrollInvite(_) => Ok(()),
        _ => Err(CoreError::new(ErrorCode::Schema, "no es una inscripción")),
    }
}

/// Si quien hizo su inscripción a la hora `enrolled` debe esperar todavía antes de dar de alta
/// su cuenta. Devuelve la hora a la que ya no espera a nadie más, o `None` si puede hacerlo.
///
/// Espera a que haya cinco inscripciones nuevas, contando la suya: si se diera de alta sola,
/// se sabría de quién es la cuenta. Como mucho, hasta la última hora que permite que la cuenta
/// sirva a las 24 horas de inscribirse.
///
/// `before` es el corte del nivel 2 que había al inscribirse y `cut`, el último; `None` si el
/// nodo dijo que no había. Sin un `before` reciente no se puede saber quién es nuevo, y se
/// espera hasta el final.
///
/// # Errors
/// Los de [`check_entry`]; `E_WITNESS_QUORUM` si un corte no está confirmado; `E_CUT_GROUP` si
/// no es del nivel 2, que es donde entran los invitados.
pub fn account_wait(
    ctx: &dyn ListContext,
    before: Option<&[u8]>,
    cut: Option<&[u8]>,
    enrolled: i64,
    now: i64,
) -> Result<Option<i64>, CoreError> {
    let last = last_mark(enrolled.saturating_add(ACCOUNT_WAIT));
    let until = last.saturating_sub(MARK).saturating_sub(DELIVERY);
    if now >= until {
        return Ok(None);
    }
    let level2 = |cut: Option<&[u8]>| {
        let Some(cut) = cut else { return Ok(None) };
        match confirmed_cut(cut, ctx)?.1 {
            cut if cut.group == Group::Level2 => Ok(Some(cut)),
            _ => Err(CoreError::new(ErrorCode::CutGroup, "no es del nivel 2")),
        }
    };
    let (before, cut) = (level2(before)?, level2(cut)?);
    // El de antes lo eligió el nodo. Si falta o es viejo, gente que ya estaba parecería nueva.
    let oldest = last_mark(enrolled).saturating_sub(CUT_REFRESH);
    let before = before.filter(|cut| cut.as_of >= oldest);
    // En un corte anterior a esa hora todavía no está la persona.
    let cut = cut.filter(|cut| cut.as_of >= first_mark(enrolled));
    let (Some(before), Some(cut)) = (before, cut) else {
        return Ok(Some(until));
    };
    // Los compromisos van en orden.
    let known = |c: &[u8; 32]| before.commitments.binary_search(c).is_ok();
    let new = cut.commitments.iter().filter(|c| !known(c)).count();
    Ok((new < COMPANY).then_some(until))
}

/// Primera hora fija a la que llega a tiempo una entrada hecha ahora.
const fn first_mark(now: i64) -> i64 {
    next_mark(now.saturating_add(DELIVERY))
}

fn same_confirmed(sent: &[u8], answer: &[u8], ctx: &dyn ListContext) -> Result<Entry, CoreError> {
    let (sent, answer) = (check_entry(sent, ctx)?, check_entry(answer, ctx)?);
    if sent.id() != answer.id() {
        return Err(CoreError::new(ErrorCode::IdMismatch, "es otra entrada"));
    }
    confirmed(&answer)?;
    Ok(answer)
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
