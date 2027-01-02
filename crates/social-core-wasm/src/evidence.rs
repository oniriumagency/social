//! Los comprobantes de quién firma lo que llega de la pasarela y con qué nivel (ADR-065).

use social_core::list::ListContext;
use wasm_bindgen::prelude::*;

use crate::account::{key, seconds};
use crate::to_js;

/// Las llaves que trae la app: las de los testigos y la que firma las primeras invitaciones.
pub(crate) struct Keys {
    pub(crate) witnesses: Vec<[u8; 32]>,
    pub(crate) invite_root: [u8; 32],
}

impl Keys {
    /// Para comprobar cortes y cuentas, que no llevan firmas de la llave de arranque. Con
    /// ceros, que no son una llave válida, cualquier firma suya se rechaza.
    pub(crate) fn witnesses(keys: &[String]) -> Result<Self, JsError> {
        Ok(Self {
            witnesses: keys.iter().map(|k| key(k)).collect::<Result<_, _>>()?,
            invite_root: [0; 32],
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

/// Comprobantes ya comprobados. Hay que llamar a `free()` al terminar.
#[wasm_bindgen]
pub struct Evidence {
    keys: Keys,
    inner: social_core::Evidence,
}

#[wasm_bindgen]
impl Evidence {
    /// Sin ninguno todavía. `witnesses` son las llaves de los testigos que trae la app.
    ///
    /// # Errors
    /// Si alguna no es una llave.
    #[wasm_bindgen(constructor)]
    #[allow(
        clippy::needless_pass_by_value,
        reason = "wasm-bindgen solo recibe listas por valor"
    )]
    pub fn new(witnesses: Vec<String>) -> Result<Evidence, JsError> {
        Ok(Self {
            keys: Keys::witnesses(&witnesses)?,
            inner: social_core::Evidence::default(),
        })
    }

    /// Añade un `device.grant`.
    ///
    /// # Errors
    /// Con el código de lo que no cumpla. Lo ya añadido sigue valiendo.
    #[wasm_bindgen(js_name = addGrant)]
    pub fn add_grant(&mut self, event: &[u8]) -> Result<(), JsError> {
        self.inner.add_grant(event).map_err(|e| to_js(&e))
    }

    /// Añade una entrada de la lista confirmada por los testigos.
    ///
    /// # Errors
    /// Con el código de lo que no cumpla. Lo ya añadido sigue valiendo.
    #[wasm_bindgen(js_name = addEntry)]
    pub fn add_entry(&mut self, entry: &[u8]) -> Result<(), JsError> {
        self.inner
            .add_entry(entry, &self.keys)
            .map_err(|e| to_js(&e))
    }

    /// Valida un evento por completo.
    ///
    /// # Errors
    /// Con el código del primer paso que falle.
    pub fn check(&self, event: &[u8]) -> Result<(), JsError> {
        self.inner.check(event).map(|_| ()).map_err(|e| to_js(&e))
    }

    /// Nivel que demuestran para `account` en el instante `at`, en segundos.
    ///
    /// # Errors
    /// Si no es una cuenta o una hora.
    pub fn level(&self, account: &str, at: f64) -> Result<Option<u8>, JsError> {
        Ok(self.inner.level(&key(account)?, seconds(at)?))
    }
}
