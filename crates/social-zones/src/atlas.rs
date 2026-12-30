//! De la ubicación a la zona, sin salir del dispositivo (`docs/07` §4).

use std::collections::BTreeMap;

use h3o::{CellIndex, Resolution};
use serde::Serialize;

use crate::{Coordinates, Manifest, Pack, ZoneError, ZoneRecord, zone_id};

/// Nivel de barrio.
pub const BARRIO: u8 = 5;
/// Nivel de localidad, la precisión por defecto (R4).
pub const LOCALITY: u8 = 4;
const CITY: u8 = 3;

/// Dónde cae una ubicación.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Resolved {
    /// La zona a la precisión pedida. Se queda en el dispositivo: puede tener muy poca gente.
    /// Es lo que hay que pasar como `current` la próxima vez.
    pub chosen: ZoneRecord,
    /// La que se puede publicar: `chosen` o el primer ancestro con gente suficiente (R5).
    pub public: ZoneRecord,
}

/// El catálogo en memoria, con los paquetes que se hayan descargado.
#[derive(Debug, Clone)]
pub struct Atlas {
    manifest: Manifest,
    packs: BTreeMap<String, Pack>,
}

impl Atlas {
    /// Sin ningún paquete todavía.
    #[must_use]
    pub fn new(manifest: Manifest) -> Self {
        Self {
            manifest,
            packs: BTreeMap::new(),
        }
    }

    /// Versión del catálogo.
    #[must_use]
    pub fn catalog(&self) -> u32 {
        self.manifest.catalog
    }

    /// El índice, con las fuentes que hay que citar.
    #[must_use]
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// Paquete que hay que descargar para resolver `here`. Pedirlo dice en qué región del
    /// tamaño de un área metropolitana está. Si la región no tiene paquete no se pide nada.
    #[must_use]
    pub fn missing(&self, here: &Coordinates) -> Option<String> {
        let name = pack_name(here.cell);
        let listed = self.manifest.files.iter().any(|f| f.name == name);
        (listed && !self.packs.contains_key(&name)).then_some(name)
    }

    /// Añade un paquete descargado, tras comprobarlo contra el índice.
    ///
    /// # Errors
    /// [`ZoneError::FileMismatch`] o [`ZoneError::Format`].
    pub fn add(&mut self, name: &str, bytes: &[u8]) -> Result<(), ZoneError> {
        let pack = self.manifest.pack(name, bytes)?;
        self.packs.insert(name.to_owned(), pack);
        Ok(())
    }

    /// Zona de `here` con la precisión `precision`, o la del nivel siguiente si ahí no existe.
    ///
    /// `current` es la zona en la que estaba, si se sigue al usuario: solo se cambia cuando se
    /// ha adentrado más de una celda en la vecina (R7). `crowded` dice si una zona llega al
    /// umbral de gente (R5); de una que no se sepa hay que contestar que no.
    ///
    /// # Errors
    /// [`ZoneError::PackNeeded`] o [`ZoneError::Precision`].
    pub fn resolve(
        &self,
        here: &Coordinates,
        precision: u8,
        current: Option<&str>,
        crowded: impl Fn(&str) -> bool,
    ) -> Result<Resolved, ZoneError> {
        if precision > BARRIO {
            return Err(ZoneError::Precision);
        }
        let mut path = self
            .path(here.cell, precision)
            .ok_or(ZoneError::PackNeeded)?;
        if let Some(current) = current
            && !is(&path, current)
        {
            let around: Vec<CellIndex> = here.cell.grid_disk(1);
            if let Some(kept) = around
                .into_iter()
                .filter_map(|cell| self.path(cell, precision))
                .find(|path| is(path, current))
            {
                path = kept;
            }
        }
        let public = path
            .iter()
            .find(|z| z.level == 0 || crowded(&z.id))
            .ok_or(ZoneError::Format)?
            .clone();
        let chosen = path.into_iter().next().ok_or(ZoneError::Format)?;
        Ok(Resolved { chosen, public })
    }

    /// De la zona de una celda a la global, desde la precisión pedida. `None` si falta el
    /// paquete de su región.
    fn path(&self, cell: CellIndex, precision: u8) -> Option<Vec<ZoneRecord>> {
        let name = pack_name(cell);
        let known = match self.packs.get(&name) {
            Some(pack) => climb(pack, cell),
            None if self.manifest.files.iter().any(|f| f.name == name) => return None,
            None => None,
        };
        let mut path = known.unwrap_or_else(|| synthetic(cell));
        path.retain(|z| z.level <= precision);
        Some(path)
    }
}

fn is(path: &[ZoneRecord], id: &str) -> bool {
    path.first().is_some_and(|z| z.id == id)
}

fn pack_name(cell: CellIndex) -> String {
    format!("{}.bin", up(cell, Resolution::Three))
}

fn up(cell: CellIndex, to: Resolution) -> CellIndex {
    // Siempre hay padre: las celdas son de resolución 9.
    cell.parent(to).unwrap_or(cell)
}

/// `None` si el paquete no cubre la celda o le falta un ancestro.
fn climb(pack: &Pack, cell: CellIndex) -> Option<Vec<ZoneRecord>> {
    let mut zone = pack.find(u64::from(cell))?;
    let mut path = vec![zone.clone()];
    while let Some(parent) = &zone.parent {
        let next = pack.zone(parent)?;
        // Un nivel que no baja daría vueltas para siempre.
        if next.level >= zone.level {
            return None;
        }
        zone = next;
        path.push(zone.clone());
    }
    (zone.level == 0).then_some(path)
}

/// Donde el catálogo no llega: barrio y ciudad son celdas H3 y no se sabe el país. No tienen
/// nombre; lo pone la interfaz.
fn synthetic(cell: CellIndex) -> Vec<ZoneRecord> {
    let zone = |level, id: String, parent: Option<String>, source: &str| ZoneRecord {
        id,
        level,
        parent,
        names: BTreeMap::new(),
        country: None,
        source: source.to_owned(),
    };
    let global = zone_id("global");
    let city = zone_id(&format!("h3r5:{}", up(cell, Resolution::Five)));
    let barrio = zone_id(&format!("h3r7:{}", up(cell, Resolution::Seven)));
    vec![
        zone(BARRIO, barrio, Some(city.clone()), "h3"),
        zone(CITY, city, Some(global.clone()), "h3"),
        zone(0, global, None, "fixed"),
    ]
}
