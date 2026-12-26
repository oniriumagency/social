//! Llaves en el navegador (ADR-022, ADR-040).
//!
//! [`WebDeviceKey`] envuelve una llave Ed25519 de WebCrypto que no se puede exportar: la
//! crea y la usa el navegador, y aquí solo hay un asa. [`passkey_secret`] obtiene de una
//! passkey (WebAuthn, extensión PRF) el secreto que abre lo guardado en este navegador, y
//! exige huella, rostro o PIN cada vez.

use js_sys::{Array, Object, Reflect, Uint8Array};
use wasm_bindgen::{JsCast as _, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Crypto, CryptoKey, CryptoKeyPair, SubtleCrypto};
use zeroize::Zeroizing;

use crate::{CryptoError, SIGNATURE_LEN, SecretKey32, Signature, VerifyingKey, random_array};

const ALGORITHM: &str = "Ed25519";
/// Lo que se pide a la passkey. Cambiarlo dejaría sin abrir lo ya guardado.
const PRF_INPUT: &[u8] = b"social/v1/account-seal";
/// Lo que firma una llave para probarse. Nunca es un identificador, que mide 32 bytes.
const PAIR_CHECK: &[u8] = b"social/v1/device-key-check";
/// Nombre que muestra el gestor de contraseñas. No dice nada de la cuenta.
const PASSKEY_NAME: &str = "Social";
/// Tiempo para poner la huella o el PIN.
const PASSKEY_TIMEOUT_MS: u32 = 120_000;

/// Llave de dispositivo que guarda el navegador y no se puede copiar.
pub struct WebDeviceKey {
    pair: CryptoKeyPair,
    public: VerifyingKey,
}

impl WebDeviceKey {
    /// Crea una llave nueva, no exportable.
    ///
    /// # Errors
    /// [`CryptoError::WebKeyUnsupported`] si el navegador no tiene Ed25519.
    pub async fn generate() -> Result<Self, CryptoError> {
        let unsupported = |_: JsValue| CryptoError::WebKeyUnsupported;
        let usages = Array::of2(&"sign".into(), &"verify".into());
        let promise = subtle()?
            .generate_key_with_str(ALGORITHM, false, &usages)
            .map_err(unsupported)?;
        let pair = JsFuture::from(promise).await.map_err(unsupported)?;
        Self::from_handle(pair).await
    }

    /// Recupera la llave desde el asa que guardó el navegador.
    ///
    /// # Errors
    /// [`CryptoError::WebKeyFailure`] si no es una llave Ed25519 de firma no exportable.
    pub async fn from_handle(handle: JsValue) -> Result<Self, CryptoError> {
        let failure = |_: JsValue| CryptoError::WebKeyFailure;
        let key = |name: &str| {
            Reflect::get(&handle, &name.into())
                .ok()
                .and_then(|k| k.dyn_into::<CryptoKey>().ok())
                .ok_or(CryptoError::WebKeyFailure)
        };
        let (private, public) = (key("privateKey")?, key("publicKey")?);
        if private.extractable() || private.type_() != "private" {
            return Err(CryptoError::WebKeyFailure);
        }
        let promise = subtle()?.export_key("raw", &public).map_err(failure)?;
        let raw = JsFuture::from(promise).await.map_err(failure)?;
        let public = VerifyingKey::from_slice(&Uint8Array::new(&raw).to_vec())?;
        let device = Self {
            pair: handle.unchecked_into(),
            public,
        };
        // Que las dos mitades sean pareja: si no, sus firmas no valdrían para nadie.
        device.sign(PAIR_CHECK).await?;
        Ok(device)
    }

    /// Asa para guardarla en el navegador. No contiene la llave.
    #[must_use]
    pub fn handle(&self) -> JsValue {
        self.pair.clone().into()
    }

    /// Llave pública.
    #[must_use]
    pub const fn verifying_key(&self) -> &VerifyingKey {
        &self.public
    }

    /// Firma con el navegador y comprueba la firma aquí antes de darla por buena.
    ///
    /// # Errors
    /// [`CryptoError::WebKeyFailure`] si el navegador no firma, o
    /// [`CryptoError::InvalidSignature`] si lo que devuelve no es válido.
    pub async fn sign(&self, message: &[u8]) -> Result<Signature, CryptoError> {
        let failure = |_: JsValue| CryptoError::WebKeyFailure;
        let private = self.pair.get_private_key();
        let promise = subtle()?
            .sign_with_str_and_u8_array(ALGORITHM, &private, message)
            .map_err(failure)?;
        let raw = Uint8Array::new(&JsFuture::from(promise).await.map_err(failure)?);
        let mut bytes = [0u8; SIGNATURE_LEN];
        if raw.length() as usize != SIGNATURE_LEN {
            return Err(CryptoError::InvalidLength);
        }
        raw.copy_to(&mut bytes);
        let signature = Signature::from_bytes(bytes);
        self.public.verify_strict(message, &signature)?;
        Ok(signature)
    }
}

/// Crea una passkey y devuelve su identificador, que no es secreto.
///
/// Que la passkey sepa dar un secreto se comprueba con [`passkey_secret`]: algunos gestores
/// no lo anuncian al crearla (`docs/spikes/S5-llaves.md` §3.2).
///
/// # Errors
/// [`CryptoError::PasskeyUnsupported`] o [`CryptoError::PasskeyDenied`].
pub async fn passkey_create() -> Result<Vec<u8>, CryptoError> {
    let algorithms = Array::new();
    // Ed25519, ES256 y RS256: lo que saben los autenticadores. No firman nada nuestro.
    for alg in [-8, -7, -257] {
        algorithms.push(&object(&[
            ("type", "public-key".into()),
            ("alg", alg.into()),
        ])?);
    }
    let options = object(&[
        ("challenge", random()?),
        ("rp", object(&[("name", PASSKEY_NAME.into())])?),
        (
            "user",
            object(&[
                ("id", random()?),
                ("name", PASSKEY_NAME.into()),
                ("displayName", PASSKEY_NAME.into()),
            ])?,
        ),
        ("pubKeyCredParams", algorithms.into()),
        (
            "authenticatorSelection",
            object(&[
                ("residentKey", "required".into()),
                ("userVerification", "required".into()),
            ])?,
        ),
        ("attestation", "none".into()),
        ("timeout", PASSKEY_TIMEOUT_MS.into()),
        ("extensions", object(&[("prf", object(&[])?)])?),
    ])?;
    let credential = ceremony("create", options).await?;
    Ok(Uint8Array::new(&get(&credential, "rawId")?).to_vec())
}

/// Pide la huella, el rostro o el PIN y devuelve el secreto de la passkey `credential_id`.
///
/// # Errors
/// [`CryptoError::PasskeyUnsupported`] si la passkey no da un secreto, o
/// [`CryptoError::PasskeyDenied`].
pub async fn passkey_secret(credential_id: &[u8]) -> Result<SecretKey32, CryptoError> {
    let allowed = Array::of1(&object(&[
        ("type", "public-key".into()),
        ("id", Uint8Array::from(credential_id).into()),
    ])?);
    let input = object(&[("first", Uint8Array::from(PRF_INPUT).into())])?;
    let options = object(&[
        ("challenge", random()?),
        ("allowCredentials", allowed.into()),
        ("userVerification", "required".into()),
        ("timeout", PASSKEY_TIMEOUT_MS.into()),
        (
            "extensions",
            object(&[("prf", object(&[("eval", input)])?)])?,
        ),
    ])?;
    let credential = ceremony("get", options).await?;
    let results = method(&credential, "getClientExtensionResults")?
        .call0(&credential)
        .map_err(|_| CryptoError::PasskeyUnsupported)?;
    let secret = get(&get(&get(&results, "prf")?, "results")?, "first")?;
    let secret = Uint8Array::new(&secret);
    if secret.length() != 32 {
        return Err(CryptoError::PasskeyUnsupported);
    }
    let mut bytes = Zeroizing::new([0u8; 32]);
    secret.copy_to(bytes.as_mut());
    // `Uint8Array::new` sobre un búfer es una vista: esto borra también lo que dio el navegador.
    secret.fill(0, 0, 32);
    Ok(SecretKey32::from_bytes(*bytes))
}

async fn ceremony(name: &str, options: JsValue) -> Result<JsValue, CryptoError> {
    let navigator = get(&js_sys::global(), "navigator")?;
    let credentials = get(&navigator, "credentials")?;
    let promise = method(&credentials, name)?
        .call1(&credentials, &object(&[("publicKey", options)])?)
        .map_err(|_| CryptoError::PasskeyUnsupported)?;
    let credential = JsFuture::from(js_sys::Promise::resolve(&promise))
        .await
        .map_err(|err| {
            // `NotAllowedError` es también lo que da el navegador si se agota el tiempo o
            // la passkey no está: no distingue, para no revelar cuáles hay.
            match get(&err, "name").ok().and_then(|n| n.as_string()) {
                Some(n) if n == "NotAllowedError" || n == "AbortError" => {
                    CryptoError::PasskeyDenied
                }
                _ => CryptoError::PasskeyUnsupported,
            }
        })?;
    if credential.is_null() {
        return Err(CryptoError::PasskeyDenied);
    }
    Ok(credential)
}

fn subtle() -> Result<SubtleCrypto, CryptoError> {
    let crypto = Reflect::get(&js_sys::global(), &"crypto".into())
        .map_err(|_| CryptoError::WebKeyUnsupported)?;
    // Fuera de un contexto seguro (https), `subtle` no existe.
    let subtle =
        Reflect::get(&crypto, &"subtle".into()).map_err(|_| CryptoError::WebKeyUnsupported)?;
    if subtle.is_undefined() {
        return Err(CryptoError::WebKeyUnsupported);
    }
    Ok(crypto.unchecked_into::<Crypto>().subtle())
}

fn random() -> Result<JsValue, CryptoError> {
    let bytes: [u8; 32] = random_array()?;
    Ok(Uint8Array::from(bytes.as_slice()).into())
}

fn object(fields: &[(&str, JsValue)]) -> Result<JsValue, CryptoError> {
    let object = Object::new();
    for (name, value) in fields {
        Reflect::set(&object, &(*name).into(), value)
            .map_err(|_| CryptoError::PasskeyUnsupported)?;
    }
    Ok(object.into())
}

/// Campo de un objeto de WebAuthn. Si falta, este navegador no sirve para esto.
fn get(object: &JsValue, name: &str) -> Result<JsValue, CryptoError> {
    match Reflect::get(object, &name.into()) {
        Ok(value) if !value.is_undefined() && !value.is_null() => Ok(value),
        _ => Err(CryptoError::PasskeyUnsupported),
    }
}

fn method(object: &JsValue, name: &str) -> Result<js_sys::Function, CryptoError> {
    get(object, name)?
        .dyn_into()
        .map_err(|_| CryptoError::PasskeyUnsupported)
}
