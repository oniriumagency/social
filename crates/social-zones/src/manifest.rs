//! Índice del catálogo y registros de zona.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{CATALOG_FINGERPRINT, Pack, ZoneError};

/// Nombre del índice dentro de la carpeta del catálogo.
pub const MANIFEST_FILE: &str = "manifest.json";
/// Nombre de la lista completa de zonas.
pub const CATALOG_FILE: &str = "catalog.json";

/// Zona del catálogo (`docs/07` §2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneRecord {
    /// Identificador opaco y estable: `z_` y 12 caracteres.
    pub id: String,
    /// 0 global, 1 continente, 2 país, 3 ciudad, 4 localidad, 5 barrio.
    pub level: u8,
    /// Zona del nivel superior. Solo falta en la global.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// Nombre por idioma.
    pub names: BTreeMap<String, String>,
    /// País, desde el nivel 2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    /// `admin` si es un límite real, `h3` si es un sector de respaldo, `fixed` si es una tabla.
    pub source: String,
}

/// Archivo del catálogo con su huella.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileEntry {
    /// Nombre dentro de la carpeta del catálogo.
    pub name: String,
    /// Tamaño en bytes.
    pub bytes: u64,
    /// SHA-256 en hexadecimal.
    pub sha256: String,
}

/// Fuente de datos, para la atribución que piden las licencias.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// Quién publica el dato.
    pub name: String,
    /// Licencia, con su identificador SPDX.
    pub license: String,
    /// Página de la fuente.
    pub url: String,
    /// Versión usada.
    pub version: String,
}

/// Índice del catálogo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// Versión del catálogo. Sube con cada cambio publicado.
    pub catalog: u32,
    /// Licencia del catálogo, que es una base de datos derivada.
    pub license: String,
    /// Fuentes que hay que citar.
    pub sources: Vec<Source>,
    /// Archivos que lo componen.
    pub files: Vec<FileEntry>,
}

/// SHA-256 en hexadecimal, en minúsculas.
fn sha256_hex(bytes: &[u8]) -> String {
    social_crypto::sha256(bytes)
        .iter()
        .flat_map(|b| [b >> 4, b & 15])
        .filter_map(|n| char::from_digit(u32::from(n), 16))
        .collect()
}

impl FileEntry {
    /// Entrada del índice para un archivo.
    #[must_use]
    pub fn of(name: &str, bytes: &[u8]) -> Self {
        Self {
            name: name.to_owned(),
            bytes: bytes.len() as u64,
            sha256: sha256_hex(bytes),
        }
    }
}

impl Manifest {
    /// Huella de un índice: SHA-256 en hexadecimal de sus bytes.
    #[must_use]
    pub fn fingerprint(bytes: &[u8]) -> String {
        sha256_hex(bytes)
    }

    /// El índice que lleva dentro el programa. No hace falta pedírselo a nadie.
    ///
    /// # Errors
    /// Los de [`Self::verify`]. Una prueba comprueba que no ocurre.
    pub fn bundled() -> Result<Self, ZoneError> {
        Self::verify(include_bytes!("../../../data/zones/manifest.json"))
    }

    /// Lee el índice, solo si es el que este programa espera.
    ///
    /// # Errors
    /// [`ZoneError::Fingerprint`] si es otro, [`ZoneError::Format`] si no se entiende.
    pub fn verify(bytes: &[u8]) -> Result<Self, ZoneError> {
        Self::verify_with(bytes, CATALOG_FINGERPRINT)
    }

    /// Como [`Self::verify`], con otra huella. Para pruebas y para construir el catálogo.
    ///
    /// # Errors
    /// Los de [`Self::verify`].
    pub fn verify_with(bytes: &[u8], fingerprint: &str) -> Result<Self, ZoneError> {
        if sha256_hex(bytes) != fingerprint {
            return Err(ZoneError::Fingerprint);
        }
        serde_json::from_slice(bytes).map_err(|_| ZoneError::Format)
    }

    /// Comprueba un archivo del catálogo contra el índice.
    ///
    /// # Errors
    /// [`ZoneError::FileMismatch`] si no figura o no es idéntico.
    pub fn check(&self, name: &str, bytes: &[u8]) -> Result<(), ZoneError> {
        let entry = self.files.iter().find(|f| f.name == name);
        if entry == Some(&FileEntry::of(name, bytes)) {
            Ok(())
        } else {
            Err(ZoneError::FileMismatch)
        }
    }

    /// Lee la lista de zonas, ya comprobada contra el índice.
    ///
    /// # Errors
    /// [`ZoneError::FileMismatch`] o [`ZoneError::Format`].
    pub fn zones(&self, catalog: &[u8]) -> Result<Vec<ZoneRecord>, ZoneError> {
        self.check(CATALOG_FILE, catalog)?;
        serde_json::from_slice(catalog).map_err(|_| ZoneError::Format)
    }

    /// Lee un paquete, ya comprobado contra el índice.
    ///
    /// # Errors
    /// [`ZoneError::FileMismatch`] o [`ZoneError::Format`].
    pub fn pack(&self, name: &str, bytes: &[u8]) -> Result<Pack, ZoneError> {
        self.check(name, bytes)?;
        Pack::parse(bytes)
    }
}
