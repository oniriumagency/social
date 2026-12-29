//! Zonas (`docs/07`): el catálogo, con la comprobación de su huella, y la resolución de la
//! ubicación a una zona dentro del dispositivo.
//!
//! El catálogo no va firmado: el programa lleva la huella del índice correcto
//! ([`CATALOG_FINGERPRINT`]) y rechaza cualquier otro (ADR-048). El índice lleva a su vez el
//! SHA-256 de cada archivo, así que comprobarlo protege todo el catálogo.
//!
//! [`Atlas`] busca la zona de unas [`Coordinates`], que no se pueden serializar, mostrar ni
//! leer (I-2, R1). Lo que sale de aquí es una zona o el nombre de un paquete.

#![forbid(unsafe_code)]

mod atlas;
mod coordinates;
mod id;
mod manifest;
mod pack;

pub use atlas::{Atlas, BARRIO, LOCALITY, Resolved};
pub use coordinates::Coordinates;
pub use id::zone_id;
pub use manifest::{CATALOG_FILE, FileEntry, MANIFEST_FILE, Manifest, Source, ZoneRecord};
pub use pack::Pack;

use core::fmt;

/// SHA-256 en hexadecimal de `data/zones/manifest.json`. Lo cambia `pnpm zones:build`.
pub const CATALOG_FINGERPRINT: &str = include_str!("fingerprint.txt").trim_ascii();

/// Resolución H3 de las celdas del mapa (`docs/07` §7).
pub const CELL_RES: u8 = 9;
/// Resolución H3 de los paquetes.
pub const PACK_RES: u8 = 3;

/// Error al leer o comprobar el catálogo, con código estable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoneError {
    /// El índice no es el que este programa espera.
    Fingerprint,
    /// Un archivo no coincide con el índice, o no figura en él.
    FileMismatch,
    /// El contenido no tiene el formato esperado.
    Format,
    /// Eso no es un punto de la Tierra. No dice cuál era (I-2).
    Coordinates,
    /// La precisión no es un nivel de 0 a 5.
    Precision,
    /// Falta el paquete de la región: [`Atlas::missing`] dice cuál.
    PackNeeded,
    /// Hay más celdas, zonas o texto de los que caben en el formato.
    TooLarge,
}

impl ZoneError {
    /// Código estable.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Fingerprint => "E_ZONES_FINGERPRINT",
            Self::FileMismatch => "E_ZONES_FILE",
            Self::Format => "E_ZONES_FORMAT",
            Self::Coordinates => "E_ZONES_COORDINATES",
            Self::Precision => "E_ZONES_PRECISION",
            Self::PackNeeded => "E_ZONES_PACK_NEEDED",
            Self::TooLarge => "E_ZONES_TOO_LARGE",
        }
    }
}

impl fmt::Display for ZoneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for ZoneError {}
