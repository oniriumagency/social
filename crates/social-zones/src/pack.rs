//! Paquete de zonas de una celda H3 de resolución 3 (`docs/07` §4).
//!
//! Formato `SZP1` (enteros en little-endian):
//!
//! ```text
//! "SZP1" | versión u32 | n_celdas u32 | n_zonas u32 | bytes_json u32
//! n_celdas × (celda u64, índice de zona u32)   ordenadas por celda, sin repetir
//! JSON: lista de n_zonas registros de zona, con sus ancestros
//! ```

use crate::{ZoneError, ZoneRecord};

const MAGIC: &[u8; 4] = b"SZP1";
const VERSION: u32 = 1;
const HEADER: usize = 20;
const ENTRY: usize = 12;

/// Paquete en memoria, listo para buscar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pack {
    cells: Vec<u64>,
    zone_of: Vec<u32>,
    zones: Vec<ZoneRecord>,
}

fn u32_at(bytes: &[u8], at: usize) -> Result<u32, ZoneError> {
    bytes
        .get(at..at + 4)
        .and_then(|s| s.try_into().ok())
        .map(u32::from_le_bytes)
        .ok_or(ZoneError::Format)
}

fn len_at(bytes: &[u8], at: usize) -> Result<usize, ZoneError> {
    usize::try_from(u32_at(bytes, at)?).map_err(|_| ZoneError::Format)
}

fn count(n: usize) -> Result<[u8; 4], ZoneError> {
    u32::try_from(n)
        .map(u32::to_le_bytes)
        .map_err(|_| ZoneError::TooLarge)
}

impl Pack {
    /// Codifica un paquete. Cada entrada es (celda, índice en `zones`).
    ///
    /// # Errors
    /// [`ZoneError::Format`] si una celda se repite o un índice no existe;
    /// [`ZoneError::TooLarge`] si no cabe en el formato.
    pub fn encode(entries: &[(u64, u32)], zones: &[ZoneRecord]) -> Result<Vec<u8>, ZoneError> {
        let mut sorted = entries.to_vec();
        sorted.sort_unstable();
        let json = serde_json::to_vec(zones).map_err(|_| ZoneError::Format)?;
        let mut out = Vec::with_capacity(HEADER + sorted.len() * ENTRY + json.len());
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&VERSION.to_le_bytes());
        out.extend_from_slice(&count(sorted.len())?);
        out.extend_from_slice(&count(zones.len())?);
        out.extend_from_slice(&count(json.len())?);
        for (cell, zone) in sorted {
            out.extend_from_slice(&cell.to_le_bytes());
            out.extend_from_slice(&zone.to_le_bytes());
        }
        out.extend_from_slice(&json);
        // Lo que se publica tiene que poder leerse.
        Self::parse(&out)?;
        Ok(out)
    }

    /// Lee un paquete sin comprobar su origen. Los programas usan [`crate::Manifest::pack`].
    ///
    /// # Errors
    /// [`ZoneError::Format`] si no es válido.
    pub fn parse(bytes: &[u8]) -> Result<Self, ZoneError> {
        if bytes.get(..4) != Some(MAGIC.as_slice()) || u32_at(bytes, 4)? != VERSION {
            return Err(ZoneError::Format);
        }
        let n_zones = len_at(bytes, 12)?;
        // Con cuentas comprobadas: en WASM los tamaños son de 32 bits.
        let json_at = len_at(bytes, 8)?
            .checked_mul(ENTRY)
            .and_then(|n| n.checked_add(HEADER))
            .ok_or(ZoneError::Format)?;
        let table = bytes.get(HEADER..json_at).ok_or(ZoneError::Format)?;
        let json = bytes.get(json_at..).ok_or(ZoneError::Format)?;
        if json.len() != len_at(bytes, 16)? {
            return Err(ZoneError::Format);
        }
        let zones: Vec<ZoneRecord> = serde_json::from_slice(json).map_err(|_| ZoneError::Format)?;
        if zones.len() != n_zones {
            return Err(ZoneError::Format);
        }
        let mut cells = Vec::with_capacity(table.len() / ENTRY);
        let mut zone_of = Vec::with_capacity(table.len() / ENTRY);
        for entry in table.chunks_exact(ENTRY) {
            let (cell, zone) = entry.split_at(8);
            let cell = u64::from_le_bytes(cell.try_into().map_err(|_| ZoneError::Format)?);
            let zone = u32::from_le_bytes(zone.try_into().map_err(|_| ZoneError::Format)?);
            if usize::try_from(zone).map_or(true, |z| z >= n_zones)
                || cells.last().is_some_and(|last| *last >= cell)
            {
                return Err(ZoneError::Format);
            }
            cells.push(cell);
            zone_of.push(zone);
        }
        Ok(Self {
            cells,
            zone_of,
            zones,
        })
    }

    /// Zona hoja de una celda de resolución 9: búsqueda binaria, sin geometría.
    #[must_use]
    pub fn find(&self, cell: u64) -> Option<&ZoneRecord> {
        let at = self.cells.binary_search(&cell).ok()?;
        self.zones
            .get(usize::try_from(*self.zone_of.get(at)?).ok()?)
    }

    /// Zona por identificador, para subir a los ancestros.
    #[must_use]
    pub fn zone(&self, id: &str) -> Option<&ZoneRecord> {
        self.zones.iter().find(|z| z.id == id)
    }

    /// Celdas del paquete, ordenadas.
    #[must_use]
    pub fn cells(&self) -> &[u64] {
        &self.cells
    }
}
