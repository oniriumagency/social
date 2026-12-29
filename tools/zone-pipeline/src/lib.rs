//! Construcción del catálogo de zonas (`docs/07` §2, F1-T06).
//!
//! Entradas, todas en el repositorio salvo los límites:
//! - `data/countries.json`: países con su continente y sus nombres (CLDR 49.1).
//! - `countries/<país>.json`: qué tipo de límite de Overture hace de ciudad, localidad y barrio.
//! - `cities/<ciudad>.json`: rectángulo, versión de los datos y cuántas localidades se esperan.
//! - `target/zones/<ciudad>.geojson`: límites que descarga `pnpm zones:fetch`.
//! - `target/zones/<ciudad>.barrios.geojson`: barrios oficiales, si la ciudad los tiene. Se
//!   descargan a mano de la página que indica su archivo y se comprueban con su SHA-256.
//!
//! Reglas:
//! - Cobertura de una zona: celdas H3 de resolución 9 cuyo centro cae dentro.
//! - Zona hoja de cada celda: el barrio que la cubre; si no hay, un sector de respaldo por celda
//!   H3 de resolución 7, colgado de la localidad o de la ciudad.
//! - Si dos zonas del mismo nivel reclaman una celda, gana la más pequeña.
//! - `id`: `z_` y los primeros 60 bits de SHA-256 del identificador de origen, en base32.
//! - Los barrios oficiales sustituyen a los de Overture. Los trozos pegados con el mismo nombre
//!   son un solo barrio; los que se repiten lejos, en la misma localidad, se numeran.

#![forbid(unsafe_code)]

pub mod build;
pub mod config;

/// Error de construcción, con un mensaje para quien mantiene el catálogo.
#[derive(Debug)]
pub struct BuildError(pub String);

impl std::fmt::Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for BuildError {}

impl From<String> for BuildError {
    fn from(message: String) -> Self {
        Self(message)
    }
}

/// Añade contexto a cualquier error.
pub fn context<E: std::fmt::Display>(what: &str) -> impl Fn(E) -> BuildError + '_ {
    move |e| BuildError(format!("{what}: {e}"))
}
