//! El secreto de la cuenta, para la web. La app solo maneja un asa: el secreto vive en la
//! memoria de WASM hasta `free()`, y sale solo como frase (ADR-040). Esa memoria no protege
//! de un script inyectado en la página, que podría leerla: por eso el asa dura lo mínimo.

use social_core::{AccountError, PhraseLanguage};
use social_crypto::{SecretBytes, SecretKey32};
use wasm_bindgen::prelude::*;

pub(crate) fn to_js(err: &AccountError) -> JsError {
    JsError::new(&err.to_string())
}

/// 32 bytes en hexadecimal.
pub(crate) fn key(hex: &str) -> Result<[u8; 32], JsError> {
    social_core::decode_key(hex).map_err(|e| JsError::new(&e.to_string()))
}

/// JavaScript da los enteros como `f64`.
#[expect(
    clippy::cast_possible_truncation,
    reason = "se comprueba antes que es un entero exacto"
)]
pub(crate) fn seconds(value: f64) -> Result<i64, JsError> {
    if value.fract() == 0.0 && value.abs() <= 9_007_199_254_740_991.0 {
        Ok(value as i64)
    } else {
        Err(JsError::new("E_SCHEMA: la hora debe ser un entero"))
    }
}

/// Lo que abre la copia cifrada: el secreto de una passkey.
#[wasm_bindgen]
pub struct Lock(pub(crate) SecretKey32);

/// Secreto de una cuenta. Hay que llamar a `free()` al terminar.
#[wasm_bindgen]
pub struct AccountSecret(pub(crate) social_core::AccountSecret);

#[wasm_bindgen]
impl AccountSecret {
    /// Una cuenta nueva.
    ///
    /// # Errors
    /// Si el navegador no entrega aleatoriedad.
    pub fn generate() -> Result<AccountSecret, JsError> {
        let secret = social_core::AccountSecret::generate().map_err(|e| to_js(&e))?;
        Ok(Self(secret))
    }

    /// Recupera la cuenta de sus 24 palabras.
    ///
    /// # Errors
    /// Con el código de lo que está mal en la frase.
    #[wasm_bindgen(js_name = fromPhrase)]
    pub fn from_phrase(text: String) -> Result<AccountSecret, JsError> {
        with_text(text, social_core::AccountSecret::from_phrase)
            .map(Self)
            .map_err(|e| to_js(&e))
    }

    /// Las 24 palabras, separadas por espacios. `language` es `es` o `en`.
    ///
    /// # Errors
    /// Si el idioma no es ninguno de los dos.
    pub fn phrase(&self, language: &str) -> Result<JsValue, JsError> {
        let language = match language {
            "es" => PhraseLanguage::Spanish,
            "en" => PhraseLanguage::English,
            _ => return Err(JsError::new("E_SCHEMA: idioma sin lista de palabras")),
        };
        let phrase = self.0.phrase(language).map_err(|e| to_js(&e))?;
        // Se copia directo a JavaScript: la de WASM se borra aquí.
        Ok(JsValue::from_str(
            core::str::from_utf8(phrase.expose()).unwrap_or_default(),
        ))
    }

    /// La persona copió bien su frase.
    #[wasm_bindgen(js_name = matchesPhrase)]
    #[must_use]
    pub fn matches_phrase(&self, text: String) -> bool {
        with_text(text, |text| self.0.matches_phrase(text))
    }

    /// Identificador de la cuenta: su llave pública, en hexadecimal.
    ///
    /// # Errors
    /// No puede fallar.
    pub fn account(&self) -> Result<String, JsError> {
        let account = self.0.account().map_err(|e| to_js(&e))?;
        Ok(social_core::encode_key(&account))
    }

    /// `device.grant` firmado por la raíz, en JSON canónico.
    ///
    /// # Errors
    /// Con el código de la regla que no se cumpla.
    #[wasm_bindgen(js_name = grantDevice)]
    pub fn grant_device(
        &self,
        device: &str,
        created_at: f64,
        expires_at: f64,
        label: &str,
    ) -> Result<String, JsError> {
        let (created_at, expires_at) = (seconds(created_at)?, seconds(expires_at)?);
        self.0
            .grant_device(&key(device)?, created_at, expires_at, label)
            .map(|event| event.to_json().to_canonical_string())
            .map_err(|e| to_js(&e))
    }

    /// `device.revoke` firmado por la raíz, en JSON canónico.
    ///
    /// # Errors
    /// Con el código de la regla que no se cumpla.
    #[wasm_bindgen(js_name = revokeDevice)]
    pub fn revoke_device(&self, device: &str, created_at: f64) -> Result<String, JsError> {
        self.0
            .revoke_device(&key(device)?, seconds(created_at)?)
            .map(|event| event.to_json().to_canonical_string())
            .map_err(|e| to_js(&e))
    }

    /// `mod.action` firmado por la raíz, en JSON canónico.
    ///
    /// # Errors
    /// Con el código de la regla que no se cumpla.
    pub fn moderate(
        &self,
        target: &str,
        action: &str,
        reason_code: &str,
        created_at: f64,
    ) -> Result<String, JsError> {
        self.0
            .moderate(&key(target)?, action, reason_code, seconds(created_at)?)
            .map(|event| event.to_json().to_canonical_string())
            .map_err(|e| to_js(&e))
    }

    /// Permiso para descartar los reportes sobre `target`, firmado por la raíz, en JSON canónico.
    ///
    /// # Errors
    /// Con el código de la regla que no se cumpla.
    #[wasm_bindgen(js_name = dismissReports)]
    pub fn dismiss_reports(&self, target: &str, created_at: f64) -> Result<String, JsError> {
        self.0
            .dismiss_reports(&key(target)?, seconds(created_at)?)
            .map(|event| event.to_json().to_canonical_string())
            .map_err(|e| to_js(&e))
    }

    /// Copia cifrada para guardar en este navegador.
    ///
    /// # Errors
    /// Si el navegador no entrega aleatoriedad.
    pub fn seal(&self, lock: &Lock) -> Result<Vec<u8>, JsError> {
        self.0.seal(&lock.0).map_err(|e| to_js(&e))
    }

    /// Abre la copia cifrada de la cuenta `account`.
    ///
    /// # Errors
    /// `E_CRYPTO_AEAD` si no es la passkey o la cuenta de esa copia.
    pub fn open(lock: &Lock, sealed: &[u8], account: &str) -> Result<AccountSecret, JsError> {
        social_core::AccountSecret::open(&lock.0, sealed, &key(account)?)
            .map(Self)
            .map_err(|e| to_js(&e))
    }
}

/// Usa un texto secreto que llega de JavaScript y borra después la copia de WASM.
pub(crate) fn with_text<T>(text: String, use_it: impl FnOnce(&str) -> T) -> T {
    let bytes = SecretBytes::new(text.into_bytes());
    use_it(core::str::from_utf8(bytes.expose()).unwrap_or_default())
}
