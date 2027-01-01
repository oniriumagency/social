//! Imágenes (`docs/06` §7): se limpian aquí, en el dispositivo, antes de enviarlas (I-7).

use social_media::{Cleaned, Digest, MediaError, check, clean};
use wasm_bindgen::prelude::*;

fn to_js(err: MediaError) -> JsError {
    JsError::new(err.code())
}

/// Una imagen sin metadatos.
#[wasm_bindgen]
pub struct CleanImage {
    cleaned: Cleaned,
    digest: Digest,
}

#[wasm_bindgen]
impl CleanImage {
    /// Quita los metadatos de un JPEG, un PNG o un WebP.
    ///
    /// # Errors
    /// `E_MEDIA_FORMAT` o `E_MEDIA_CORRUPT`.
    #[wasm_bindgen(constructor)]
    pub fn new(bytes: &[u8]) -> Result<Self, JsError> {
        let cleaned = clean(bytes).map_err(to_js)?;
        let digest = Digest::of(&cleaned.bytes);
        Ok(Self { cleaned, digest })
    }

    /// El archivo limpio.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn bytes(&self) -> Vec<u8> {
        self.cleaned.bytes.clone()
    }

    /// Tipo MIME.
    #[wasm_bindgen(getter, js_name = "type")]
    #[must_use]
    pub fn kind(&self) -> String {
        self.cleaned.info.format.mime().to_owned()
    }

    /// Ancho en píxeles.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn width(&self) -> u32 {
        self.cleaned.info.width
    }

    /// Alto en píxeles.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn height(&self) -> u32 {
        self.cleaned.info.height
    }

    /// Se ve igual que la original: lo quitado no decía cómo girarla ni qué colores usar.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn faithful(&self) -> bool {
        self.cleaned.faithful
    }

    /// Cumple los límites de publicación.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn fits(&self) -> bool {
        check(&self.cleaned.bytes).is_ok()
    }

    /// Identificador de contenido, para la publicación.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn cid(&self) -> String {
        self.digest.cid()
    }

    /// La huella en hexadecimal: el `nonce` del permiso para subirla.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn digest(&self) -> String {
        to_hex(&self.digest)
    }
}

fn to_hex(digest: &Digest) -> String {
    let bytes = digest.as_bytes().iter();
    bytes.map(|b| format!("{b:02x}")).collect()
}

/// La huella de un `cid`, en hexadecimal: lo que lleva una acción de moderación sobre una imagen.
///
/// # Errors
/// `E_MEDIA_MISMATCH` si no es un `cid`.
#[wasm_bindgen(js_name = imageDigest)]
pub fn image_digest(cid: &str) -> Result<String, JsError> {
    Digest::from_cid(cid)
        .map(|digest| to_hex(&digest))
        .ok_or_else(|| JsError::new("E_MEDIA_MISMATCH"))
}

/// Comprueba una imagen recibida: que sea la de ese `cid`, cumpla los límites y no lleve
/// metadatos. Devuelve su tipo MIME real.
///
/// # Errors
/// `E_MEDIA_MISMATCH` si es otra, o el código de lo que no cumple.
#[wasm_bindgen(js_name = checkImage)]
pub fn check_image(bytes: &[u8], cid: &str) -> Result<String, JsError> {
    if Digest::of(bytes).cid() != cid {
        return Err(JsError::new("E_MEDIA_MISMATCH"));
    }
    check(bytes)
        .map(|info| info.format.mime().to_owned())
        .map_err(to_js)
}
