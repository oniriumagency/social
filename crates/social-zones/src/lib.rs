//! Catálogo de zonas (`docs/07` §2 y §4): formato de los paquetes y comprobación de su huella.
//!
//! El catálogo no va firmado: el programa lleva la huella del índice correcto
//! ([`CATALOG_FINGERPRINT`]) y rechaza cualquier otro (ADR-048). El índice lleva a su vez el
//! SHA-256 de cada archivo, así que comprobarlo protege todo el catálogo.
//!
//! La resolución de coordenadas a zona llega con F1-T07.

#![forbid(unsafe_code)]

mod manifest;
mod pack;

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
