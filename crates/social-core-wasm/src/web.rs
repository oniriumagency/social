//! La llave de dispositivo y la passkey, que usa el navegador a petición del núcleo
//! (ADR-040). JavaScript guarda el asa, pero no puede leer la llave.

use social_core::UnsignedEvent;
use social_crypto::CryptoError;
use social_crypto::web::{WebDeviceKey, passkey_create, passkey_secret};
use wasm_bindgen::prelude::*;

use crate::account::Lock;

fn to_js(err: CryptoError) -> JsError {
    JsError::new(err.code())
}

/// Crea la llave de este navegador y devuelve su asa, que se puede guardar en IndexedDB.
///
/// # Errors
/// `E_CRYPTO_WEB_KEY_UNSUPPORTED` si el navegador no sabe.
#[wasm_bindgen(js_name = createDeviceKey)]
pub async fn create_device_key() -> Result<JsValue, JsError> {
    let key = WebDeviceKey::generate().await.map_err(to_js)?;
    Ok(key.handle())
}

/// Llave pública del asa, en hexadecimal.
///
/// # Errors
/// `E_CRYPTO_WEB_KEY` si el asa no es de una llave de dispositivo no exportable.
#[wasm_bindgen(js_name = devicePublicKey)]
pub async fn device_public_key(handle: JsValue) -> Result<String, JsError> {
    let key = WebDeviceKey::from_handle(handle).await.map_err(to_js)?;
    Ok(social_core::encode_key(&key.verifying_key().to_bytes()))
}

/// Firma con la llave de este navegador un objeto JSON con `account`, `created_at`, `kind`,
/// `tags` y `content`. Devuelve el evento en JSON canónico.
///
/// # Errors
/// Con el código de la regla que el evento no cumpla.
#[wasm_bindgen(js_name = signWithDevice)]
pub async fn sign_with_device(handle: JsValue, draft: String) -> Result<String, JsError> {
    let key = WebDeviceKey::from_handle(handle).await.map_err(to_js)?;
    let core = |e: social_core::CoreError| JsError::new(&e.to_string());
    let unsigned =
        UnsignedEvent::from_draft(&draft, &key.verifying_key().to_bytes()).map_err(core)?;
    let signature = key.sign(&unsigned.id()).await.map_err(to_js)?;
    let event = unsigned
        .with_signature(signature.to_bytes())
        .map_err(core)?;
    Ok(event.to_json().to_canonical_string())
}

/// Crea una passkey. Devuelve su identificador, que no es secreto.
///
/// # Errors
/// `E_CRYPTO_PASSKEY_UNSUPPORTED` o `E_CRYPTO_PASSKEY_DENIED`.
#[wasm_bindgen(js_name = createPasskey)]
pub async fn create_passkey() -> Result<Vec<u8>, JsError> {
    passkey_create().await.map_err(to_js)
}

/// Pide la huella, el rostro o el PIN y devuelve lo que abre la copia cifrada.
///
/// # Errors
/// `E_CRYPTO_PASSKEY_UNSUPPORTED` o `E_CRYPTO_PASSKEY_DENIED`.
#[wasm_bindgen(js_name = unlockPasskey)]
pub async fn unlock_passkey(credential_id: Vec<u8>) -> Result<Lock, JsError> {
    passkey_secret(&credential_id)
        .await
        .map(Lock)
        .map_err(to_js)
}
