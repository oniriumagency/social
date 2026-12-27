//! Invitaciones, inscripción, alta y renovación en la lista, para la web (ADR-043 y ADR-047). Solo existe en el módulo de alta:
//! la frase o la passkey se abren en este mismo módulo, así que el secreto no pasa de uno a
//! otro por JavaScript.

use std::collections::BTreeMap;

use social_core::list::{Group, INVITE_PERIOD, INVITE_SLOTS, ListContext};
use social_core::{
    Invite, InviteCode, Json, account_wait, check_confirmed_account, check_confirmed_enrollment,
    check_offered_cut,
};
use wasm_bindgen::prelude::*;

use crate::account::{AccountSecret, key, seconds, to_js, with_text};

/// Las llaves que trae la app: las de los testigos y la que firma las primeras invitaciones.
struct Keys {
    witnesses: Vec<[u8; 32]>,
    invite_root: [u8; 32],
}

impl Keys {
    /// Para comprobar cortes y cuentas, que no llevan firmas de la llave de arranque. Con
    /// ceros, que no son una llave válida, cualquier firma suya se rechaza.
    fn witnesses(keys: &[String]) -> Result<Self, JsError> {
        Ok(Self {
            witnesses: keys.iter().map(|k| key(k)).collect::<Result<_, _>>()?,
            invite_root: [0; 32],
        })
    }

    fn with_root(keys: &[String], invite_root: &str) -> Result<Self, JsError> {
        Ok(Self {
            invite_root: key(invite_root)?,
            ..Self::witnesses(keys)?
        })
    }
}

impl ListContext for Keys {
    fn invite_root_key(&self) -> [u8; 32] {
        self.invite_root
    }
    // Solo firma una clase que la app no recibe.
    fn emergency_key(&self) -> [u8; 32] {
        [0; 32]
    }
    fn witness_set(&self, number: i64) -> Option<Vec<[u8; 32]>> {
        (number == 1).then(|| self.witnesses.clone())
    }
}

#[wasm_bindgen]
impl AccountSecret {
    /// Entrada que da de alta o renueva la cuenta con el corte `cut`, en sus bytes exactos.
    ///
    /// # Errors
    /// Con el código de la regla que no cumpla el corte, o `E_CRYPTO_NOT_A_MEMBER`.
    #[wasm_bindgen(js_name = accountEntry)]
    pub fn account_entry(
        &self,
        witnesses: Vec<String>,
        cut: &[u8],
        now: f64,
        last_epoch: Option<f64>,
    ) -> Result<Vec<u8>, JsError> {
        let last_epoch = last_epoch.map(seconds).transpose()?;
        self.0
            .account_entry(
                &Keys::witnesses(&witnesses)?,
                cut,
                seconds(now)?,
                last_epoch,
            )
            .map_err(|e| to_js(&e))
    }

    /// Invitación con la casilla `slot` del periodo de `now` y el corte `cut` de quienes
    /// invitan. Con `share`, dice cuál es esta cuenta.
    ///
    /// # Errors
    /// Con el código de la regla que no cumpla el corte, o `E_CRYPTO_NOT_A_MEMBER`.
    #[wasm_bindgen(js_name = offerInvite)]
    pub fn offer_invite(
        &self,
        witnesses: Vec<String>,
        cut: &[u8],
        now: f64,
        slot: u8,
        share: bool,
    ) -> Result<InviteOffer, JsError> {
        self.0
            .offer_invite(
                &Keys::witnesses(&witnesses)?,
                cut,
                seconds(now)?,
                slot.into(),
                share,
            )
            .map(InviteOffer)
            .map_err(|e| to_js(&e))
    }

    /// Entrada que inscribe a esta persona con la invitación del paquete `parcel`.
    ///
    /// # Errors
    /// Con el código de lo que está mal: `E_ENTRY_WINDOW` si venció.
    #[wasm_bindgen(js_name = enrollEntry)]
    pub fn enroll_entry(
        &self,
        invite_root: &str,
        code: String,
        parcel: &[u8],
        now: f64,
    ) -> Result<Vec<u8>, JsError> {
        let keys = Keys::with_root(&[], invite_root)?;
        let now = seconds(now)?;
        with_text(code, |code| {
            let code = InviteCode::from_text(code)?;
            let invite = Invite::open(&code, parcel)?;
            self.0.enroll_entry(&keys, &code, &invite, now)
        })
        .map_err(|e| to_js(&e))
    }
}

/// Una invitación recién hecha.
#[wasm_bindgen]
pub struct InviteOffer(social_core::Offer);

#[wasm_bindgen]
impl InviteOffer {
    /// El código que se da al invitado. Es un secreto: quien lo tenga puede usarlo.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn code(&self) -> JsValue {
        // Se copia directo a JavaScript: la de WASM se borra aquí.
        let code = self.0.code.to_text();
        JsValue::from_str(core::str::from_utf8(code.expose()).unwrap_or_default())
    }

    /// Lo que guarda el nodo.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn parcel(&self) -> Vec<u8> {
        self.0.parcel.clone()
    }

    /// Hasta cuándo se puede usar, en segundos.
    #[wasm_bindgen(getter, js_name = expiresAt)]
    #[must_use]
    pub fn expires_at(&self) -> f64 {
        self.0.expires_at as f64
    }
}

/// Periodo de 30 días en que cae `now`, para saber qué casillas se gastaron ya.
///
/// # Errors
/// Si la hora no es un entero.
#[wasm_bindgen(js_name = invitePeriod)]
pub fn invite_period(now: f64) -> Result<f64, JsError> {
    Ok(seconds(now)?.div_euclid(INVITE_PERIOD) as f64)
}

/// Casillas de cada periodo.
#[wasm_bindgen(js_name = inviteSlots)]
#[must_use]
pub fn invite_slots() -> f64 {
    INVITE_SLOTS as f64
}

/// Nombre del paquete de un código en el nodo, en hexadecimal.
///
/// # Errors
/// `E_INVITE_CODE` si el código está mal copiado.
#[wasm_bindgen(js_name = inviteBox)]
pub fn invite_box(code: String) -> Result<String, JsError> {
    with_text(code, |code| InviteCode::from_text(code)?.box_id())
        .map(|name| social_core::encode_key(&name))
        .map_err(|e| to_js(&e))
}

/// Abre un paquete con su código. Devuelve en JSON `expires_at` y, si quien invita quiso
/// decirlo, `from`, que no está comprobado.
///
/// # Errors
/// `E_CRYPTO_AEAD` si no es el de este código o está dañado.
#[wasm_bindgen(js_name = openInvite)]
pub fn open_invite(code: String, parcel: &[u8]) -> Result<String, JsError> {
    let invite = with_text(code, |code| {
        Invite::open(&InviteCode::from_text(code)?, parcel)
    })
    .map_err(|e| to_js(&e))?;
    let mut out = BTreeMap::from([("expires_at".to_owned(), Json::Int(invite.expires_at))]);
    if let Some(from) = invite.from {
        out.insert("from".to_owned(), social_core::encode_key(&from).into());
    }
    Ok(Json::Object(out).to_canonical_string())
}

/// Comprueba que `answer` es la inscripción `sent`, confirmada por los testigos.
///
/// # Errors
/// Con el código de lo que está mal.
#[wasm_bindgen(js_name = checkConfirmedEnrollment)]
pub fn check_enrollment(
    witnesses: Vec<String>,
    invite_root: &str,
    sent: &[u8],
    answer: &[u8],
) -> Result<(), JsError> {
    let keys = Keys::with_root(&witnesses, invite_root)?;
    check_confirmed_enrollment(sent, answer, &keys).map_err(|e| JsError::new(&e.to_string()))
}

/// Hasta cuándo espera, como mucho, quien se inscribió a la hora `enrolled` antes de dar de
/// alta su cuenta. Nada si ya puede. `before` es el corte del nivel 2 de entonces y `cut`, el
/// último.
///
/// # Errors
/// Con el código de la regla que no cumpla un corte.
#[wasm_bindgen(js_name = accountWait)]
pub fn wait(
    witnesses: Vec<String>,
    before: Option<Vec<u8>>,
    cut: Option<Vec<u8>>,
    enrolled: f64,
    now: f64,
) -> Result<Option<f64>, JsError> {
    account_wait(
        &Keys::witnesses(&witnesses)?,
        before.as_deref(),
        cut.as_deref(),
        seconds(enrolled)?,
        seconds(now)?,
    )
    .map(|until| until.map(|until| until as f64))
    .map_err(|e| JsError::new(&e.to_string()))
}

/// Comprueba el corte que ofrece un nodo como el último de `group`. Devuelve su número.
/// `seen` es el más alto que ha visto la app de ese grupo.
///
/// # Errors
/// Con el código de lo que está mal: `E_CUT_STALE` si es viejo.
#[wasm_bindgen(js_name = checkOfferedCut)]
pub fn check_offered(
    witnesses: Vec<String>,
    cut: &[u8],
    group: &str,
    now: f64,
    seen: Option<f64>,
) -> Result<f64, JsError> {
    let group = Group::parse(group).ok_or_else(|| JsError::new("E_CUT_GROUP: grupo"))?;
    let seen = seen.map(seconds).transpose()?;
    let ctx = Keys::witnesses(&witnesses)?;
    check_offered_cut(cut, group, &ctx, seconds(now)?, seen)
        .map(|number| number as f64)
        .map_err(|e| JsError::new(&e.to_string()))
}

/// Comprueba que `answer` es la entrada `sent`, confirmada por los testigos. Devuelve en JSON
/// `level`, `epoch`, `valid_from`, `valid_until` y, si lo tiene, `level_until`.
///
/// # Errors
/// Con el código de lo que está mal.
#[wasm_bindgen(js_name = checkConfirmedAccount)]
pub fn check_confirmed(
    witnesses: Vec<String>,
    sent: &[u8],
    answer: &[u8],
) -> Result<String, JsError> {
    let account = check_confirmed_account(sent, answer, &Keys::witnesses(&witnesses)?)
        .map_err(|e| JsError::new(&e.to_string()))?;
    let mut out = BTreeMap::from([
        ("level".to_owned(), Json::Int(account.level.into())),
        ("epoch".to_owned(), Json::Int(account.epoch)),
        ("valid_from".to_owned(), Json::Int(account.valid_from)),
        ("valid_until".to_owned(), Json::Int(account.valid_until)),
    ]);
    if let Some(until) = account.level_until {
        out.insert("level_until".to_owned(), Json::Int(until));
    }
    Ok(Json::Object(out).to_canonical_string())
}
