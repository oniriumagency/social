//! La zona del usuario (`docs/07` §4). La ubicación la pide este módulo al navegador y se
//! queda en su memoria: JavaScript recibe un asa que no puede leer (I-2).

use social_zones::{Atlas, CATALOG_FILE, Manifest, ZoneError};
use wasm_bindgen::prelude::*;

fn to_js(err: ZoneError) -> JsError {
    JsError::new(err.code())
}

/// Dónde está el dispositivo. No tiene nada que leer: solo sirve para [`ZoneAtlas`]. Quien lo
/// pide llama a `free()` en cuanto termina.
#[wasm_bindgen]
pub struct Whereabouts(social_zones::Coordinates);

/// El catálogo de zonas de este programa, con los paquetes que se hayan descargado.
#[wasm_bindgen]
pub struct ZoneAtlas(Atlas);

#[wasm_bindgen]
impl ZoneAtlas {
    /// Sin ningún paquete todavía.
    ///
    /// # Errors
    /// `E_ZONES_FINGERPRINT` si el programa se compiló con un catálogo a medias.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Result<Self, JsError> {
        Manifest::bundled()
            .map(|m| Self(Atlas::new(m)))
            .map_err(to_js)
    }

    /// Versión del catálogo.
    #[must_use]
    pub fn catalog(&self) -> u32 {
        self.0.catalog()
    }

    /// Nombre del archivo con la lista de todas las zonas, para elegir a mano.
    #[wasm_bindgen(js_name = listFile)]
    #[must_use]
    pub fn list_file(&self) -> String {
        CATALOG_FILE.to_owned()
    }

    /// La lista de todas las zonas en JSON, tal como se publicó.
    ///
    /// # Errors
    /// `E_ZONES_FILE` si no es la que publica Social.
    pub fn list(&self, bytes: &[u8]) -> Result<String, JsError> {
        let zones = self.0.manifest().zones(bytes).map_err(to_js)?;
        serde_json::to_string(&zones).map_err(|_| to_js(ZoneError::Format))
    }

    /// Licencia y fuentes que hay que citar: `{"license":…,"sources":[…]}` en JSON.
    ///
    /// # Errors
    /// No puede fallar.
    pub fn credits(&self) -> Result<String, JsError> {
        let manifest = self.0.manifest();
        serde_json::to_string(&serde_json::json!({
            "license": manifest.license,
            "sources": manifest.sources,
        }))
        .map_err(|_| to_js(ZoneError::Format))
    }

    /// Archivo que hay que descargar para resolver `here`, si falta alguno.
    #[must_use]
    pub fn missing(&self, here: &Whereabouts) -> Option<String> {
        self.0.missing(&here.0)
    }

    /// Añade un paquete descargado.
    ///
    /// # Errors
    /// `E_ZONES_FILE` si no es el que publica Social.
    pub fn add(&mut self, name: &str, bytes: &[u8]) -> Result<(), JsError> {
        self.0.add(name, bytes).map_err(to_js)
    }

    /// Zona de `here`: `{"chosen":zona,"public":zona}` en JSON. `crowded` son las zonas que
    /// llegan al umbral de gente.
    ///
    /// # Errors
    /// `E_ZONES_PACK_NEEDED` o `E_ZONES_PRECISION`.
    #[allow(clippy::needless_pass_by_value)] // Lo pide wasm-bindgen.
    pub fn resolve(
        &self,
        here: &Whereabouts,
        precision: u8,
        current: Option<String>,
        crowded: Vec<String>,
    ) -> Result<String, JsError> {
        let found = self
            .0
            .resolve(&here.0, precision, current.as_deref(), |id| {
                crowded.iter().any(|c| c == id)
            })
            .map_err(to_js)?;
        serde_json::to_string(&found).map_err(|_| to_js(ZoneError::Format))
    }
}

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod device {
    use js_sys::{Function, Object, Promise, Reflect};
    use social_zones::Coordinates;
    use wasm_bindgen::prelude::*;
    use wasm_bindgen_futures::JsFuture;

    use super::{Whereabouts, to_js};

    #[wasm_bindgen]
    extern "C" {
        type Geolocation;
        type Position;
        type Coords;
        type PositionError;

        #[wasm_bindgen(thread_local_v2, js_namespace = navigator, js_name = geolocation)]
        static GEOLOCATION: Option<Geolocation>;

        #[wasm_bindgen(method, js_name = getCurrentPosition)]
        fn get_current_position(
            this: &Geolocation,
            found: &Function,
            failed: &Function,
            options: &JsValue,
        );
        #[wasm_bindgen(method, getter)]
        fn coords(this: &Position) -> Coords;
        #[wasm_bindgen(method, getter)]
        fn latitude(this: &Coords) -> f64;
        #[wasm_bindgen(method, getter)]
        fn longitude(this: &Coords) -> f64;
        #[wasm_bindgen(method, getter)]
        fn accuracy(this: &Coords) -> Option<f64>;
        #[wasm_bindgen(method, getter)]
        fn code(this: &PositionError) -> Option<f64>;
    }

    /// Sin pedir la precisión máxima: una celda mide unos 350 m y no hace falta el GPS.
    const TIMEOUT_MS: f64 = 30_000.0;

    /// Pide la ubicación, una sola vez. El navegador pregunta antes a la persona.
    ///
    /// # Errors
    /// `E_ZONES_LOCATION_DENIED` si no da permiso, `E_ZONES_LOCATION_UNAVAILABLE` si no se
    /// puede saber y `E_ZONES_LOCATION_UNCERTAIN` si el margen de error pasa de `max_error`
    /// metros. Con un margen de kilómetros la zona podría ser otra.
    #[wasm_bindgen(js_name = locateDevice)]
    pub async fn locate_device(max_error: Option<f64>) -> Result<Whereabouts, JsError> {
        let unavailable = || JsError::new("E_ZONES_LOCATION_UNAVAILABLE");
        let options = Object::new();
        Reflect::set(&options, &"timeout".into(), &TIMEOUT_MS.into()).map_err(|_| unavailable())?;
        let asked = GEOLOCATION.with(|geolocation| {
            geolocation.as_ref().map(|g| {
                Promise::new(&mut |found, failed| {
                    g.get_current_position(&found, &failed, &options);
                })
            })
        });
        match JsFuture::from(asked.ok_or_else(unavailable)?).await {
            Ok(position) => {
                let coords = position.unchecked_into::<Position>().coords();
                if let Some(max) = max_error
                    && coords.accuracy().is_none_or(|error| error > max)
                {
                    return Err(JsError::new("E_ZONES_LOCATION_UNCERTAIN"));
                }
                Coordinates::new(coords.latitude(), coords.longitude())
                    .map(Whereabouts)
                    .map_err(to_js)
            }
            // 1 es PERMISSION_DENIED.
            Err(err) if err.unchecked_ref::<PositionError>().code() == Some(1.0) => {
                Err(JsError::new("E_ZONES_LOCATION_DENIED"))
            }
            Err(_) => Err(unavailable()),
        }
    }
}
