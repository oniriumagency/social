//! Alta y renovación en la lista, para la web (ADR-043). Solo existe en el módulo de alta:
//! la frase o la passkey se abren en este mismo módulo, así que el secreto no pasa de uno a
//! otro por JavaScript.

use std::collections::BTreeMap;

use social_core::list::{Group, ListContext};
use social_core::{Json, check_confirmed_account, check_offered_cut};
use wasm_bindgen::prelude::*;

use crate::account::{AccountSecret, key, seconds, to_js};

/// Los testigos que trae la app. Es todo lo que hace falta para comprobar cortes y cuentas.
struct Witnesses(Vec<[u8; 32]>);

impl Witnesses {
    fn new(keys: &[String]) -> Result<Self, JsError> {
        keys.iter()
            .map(|k| key(k))
            .collect::<Result<_, _>>()
            .map(Self)
    }
}

impl ListContext for Witnesses {
    // Estas dos llaves solo firman clases que la app no recibe. Con ceros, que no son una
    // llave válida, cualquier firma suya se rechaza.
    fn invite_root_key(&self) -> [u8; 32] {
        [0; 32]
    }
    fn emergency_key(&self) -> [u8; 32] {
        [0; 32]
    }
    fn witness_set(&self, number: i64) -> Option<Vec<[u8; 32]>> {
        (number == 1).then(|| self.0.clone())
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
            .account_entry(&Witnesses::new(&witnesses)?, cut, seconds(now)?, last_epoch)
            .map_err(|e| to_js(&e))
    }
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
    let ctx = Witnesses::new(&witnesses)?;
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
    let account = check_confirmed_account(sent, answer, &Witnesses::new(&witnesses)?)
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
