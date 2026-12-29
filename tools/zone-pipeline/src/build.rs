//! De límites administrativos a catálogo y paquetes.

use std::collections::{BTreeMap, BTreeSet};

use geo::{ChamberlainDuquetteArea, InteriorPoint, MultiPolygon};
use h3o::geom::{ContainmentMode, TilerBuilder};
use h3o::{CellIndex, LatLng, Resolution};
use serde::Serialize;
use serde_json::Value;
use social_zones::{
    CATALOG_FILE, CELL_RES, FileEntry, MANIFEST_FILE, Manifest, PACK_RES, Pack, Source, ZoneRecord,
};

use crate::config::{City, Country, Rule};
use crate::{BuildError, context};

/// Resolución de los sectores de respaldo (`docs/07` §7).
const FALLBACK_RES: u8 = 7;
const CROCKFORD: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";
/// Licencia del catálogo: deriva de OpenStreetMap (`docs/spikes/S3-zonas.md` §3).
const LICENSE: &str = "ODbL-1.0";

const CONTINENTS: [(&str, &str, &str); 7] = [
    ("AF", "África", "Africa"),
    ("AN", "Antártida", "Antarctica"),
    ("AS", "Asia", "Asia"),
    ("EU", "Europa", "Europe"),
    (
        "NA",
        "América del Norte, Central y Caribe",
        "North and Central America and the Caribbean",
    ),
    ("OC", "Oceanía", "Oceania"),
    ("SA", "América del Sur", "South America"),
];

/// Identificador opaco y estable de una zona (`docs/07` §2).
#[must_use]
pub fn zone_id(source_id: &str) -> String {
    let digest = social_crypto::sha256(source_id.as_bytes());
    let bits = digest[..8]
        .iter()
        .fold(0u64, |acc, b| (acc << 8) | u64::from(*b))
        >> 4;
    let mut out = String::from("z_");
    for i in (0..12).rev() {
        let digit = u8::try_from((bits >> (i * 5)) & 31).unwrap_or(0);
        out.push(char::from(CROCKFORD[usize::from(digit)]));
    }
    out
}

/// Sin tildes ni mayúsculas, para comparar nombres.
fn plain(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            other => other,
        })
        .collect()
}

fn names(es: &str, en: &str) -> BTreeMap<String, String> {
    BTreeMap::from([("en".into(), en.into()), ("es".into(), es.into())])
}

fn res(n: u8) -> Result<Resolution, BuildError> {
    Resolution::try_from(n).map_err(context("resolución H3"))
}

/// Celda de resolución más gruesa que contiene a otra.
fn parent_cell(cell: CellIndex, level: u8) -> Result<CellIndex, BuildError> {
    cell.parent(res(level)?)
        .ok_or_else(|| BuildError(format!("la celda {cell} no tiene padre de nivel {level}")))
}

/// Global, continentes y países.
///
/// # Errors
/// Si un país nombra un continente que no existe.
pub fn ladder(countries: &[Country]) -> Result<Vec<ZoneRecord>, BuildError> {
    let global = zone_id("global");
    let mut out = vec![ZoneRecord {
        id: global.clone(),
        level: 0,
        parent: None,
        names: names("Global", "Global"),
        country: None,
        source: "fixed".into(),
    }];
    for (code, es, en) in CONTINENTS {
        out.push(ZoneRecord {
            id: zone_id(&format!("continent:{code}")),
            level: 1,
            parent: Some(global.clone()),
            names: names(es, en),
            country: None,
            source: "fixed".into(),
        });
    }
    for c in countries {
        if !CONTINENTS.iter().any(|(code, _, _)| *code == c.continent) {
            return Err(BuildError(format!("{}: continente desconocido", c.code)));
        }
        out.push(ZoneRecord {
            id: country_id(&c.code),
            level: 2,
            parent: Some(zone_id(&format!("continent:{}", c.continent))),
            names: names(&c.es, &c.en),
            country: Some(c.code.clone()),
            source: "fixed".into(),
        });
    }
    Ok(out)
}

fn country_id(code: &str) -> String {
    zone_id(&format!("iso3166:{code}"))
}

/// Límite leído del GeoJSON.
struct Boundary {
    source_id: String,
    subtype: String,
    name: String,
    shape: MultiPolygon<f64>,
}

impl Boundary {
    fn km2(&self) -> f64 {
        self.shape.chamberlain_duquette_unsigned_area() / 1e6
    }

    /// Celdas cuyo centro cae dentro.
    fn cells(&self) -> Result<BTreeSet<CellIndex>, BuildError> {
        let mut tiler = TilerBuilder::new(res(CELL_RES)?)
            .containment_mode(ContainmentMode::ContainsCentroid)
            .build();
        for p in &self.shape.0 {
            tiler.add(p.clone()).map_err(context(&self.name))?;
        }
        Ok(tiler.into_coverage().collect())
    }

    /// Celda de un punto interior: sitúa a las zonas demasiado pequeñas para cubrir ninguna.
    fn inner_cell(&self) -> Result<CellIndex, BuildError> {
        let p = self
            .shape
            .interior_point()
            .ok_or_else(|| BuildError(format!("{}: límite vacío", self.name)))?;
        Ok(LatLng::new(p.y(), p.x())
            .map_err(context(&self.name))?
            .to_cell(res(CELL_RES)?))
    }
}

fn read(geojson: &str) -> Result<Vec<Boundary>, BuildError> {
    let fc = geojson
        .parse::<geojson::FeatureCollection>()
        .map_err(context("GeoJSON"))?;
    let mut out = Vec::with_capacity(fc.features.len());
    for f in fc.features {
        let text = |key: &str| {
            f.property(key)
                .and_then(Value::as_str)
                .map(ToOwned::to_owned)
                .ok_or_else(|| BuildError(format!("a un límite le falta «{key}»")))
        };
        let (source_id, subtype, name) = (text("division_id")?, text("subtype")?, text("name")?);
        let geometry = f
            .geometry
            .ok_or_else(|| BuildError(format!("{name}: sin geometría")))?;
        let shape = match geo::Geometry::<f64>::try_from(geometry).map_err(context(&name))? {
            geo::Geometry::Polygon(p) => p.into(),
            geo::Geometry::MultiPolygon(mp) => mp,
            _ => return Err(BuildError(format!("{name}: no es un polígono"))),
        };
        out.push(Boundary {
            source_id: format!("overture:{source_id}"),
            subtype,
            name,
            shape,
        });
    }
    Ok(out)
}

struct Zone {
    record: ZoneRecord,
    source_id: String,
    cells: BTreeSet<CellIndex>,
}

/// Cifras para revisar el resultado antes de publicarlo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Stats {
    /// Celdas de la ciudad.
    pub city_cells: usize,
    /// Localidades.
    pub localities: usize,
    /// Celdas de la ciudad fuera de toda localidad.
    pub cells_without_locality: usize,
    /// Barrios reales.
    pub barrios: usize,
    /// Barrios reales demasiado pequeños para tener una celda: solo se eligen a mano.
    pub barrios_without_cells: usize,
    /// Celdas con barrio real.
    pub cells_with_barrio: usize,
    /// Sectores de respaldo.
    pub fallback_sectors: usize,
}

/// Una ciudad ya resuelta.
pub struct BuiltCity {
    zones: Vec<Zone>,
    leaf: BTreeMap<CellIndex, usize>,
    /// Cifras.
    pub stats: Stats,
}

/// Dueña de cada celda: si varias la reclaman, la más pequeña.
fn owners(zones: &[Zone], range: std::ops::Range<usize>) -> BTreeMap<CellIndex, usize> {
    let mut out: BTreeMap<CellIndex, usize> = BTreeMap::new();
    for i in range {
        for cell in &zones[i].cells {
            let smaller = out
                .get(cell)
                .is_none_or(|cur| zones[i].cells.len() < zones[*cur].cells.len());
            if smaller {
                out.insert(*cell, i);
            }
        }
    }
    out
}

/// La zona que tiene más celdas de `cells`; en empate, la primera.
fn main_owner(cells: &BTreeSet<CellIndex>, owner: &BTreeMap<CellIndex, usize>) -> Option<usize> {
    let mut votes: BTreeMap<usize, usize> = BTreeMap::new();
    for z in cells.iter().filter_map(|c| owner.get(c)) {
        *votes.entry(*z).or_default() += 1;
    }
    votes
        .into_iter()
        .max_by_key(|(z, n)| (*n, std::cmp::Reverse(*z)))
        .map(|(z, _)| z)
}

/// Construye una ciudad a partir de los límites descargados.
///
/// # Errors
/// Si no aparece la ciudad, o si las localidades no son las que se esperan.
pub fn city(cfg: &City, rule: &Rule, geojson: &str) -> Result<BuiltCity, BuildError> {
    let boundaries: Vec<Boundary> = read(geojson)?
        .into_iter()
        .filter(|b| {
            !b.name.trim().is_empty()
                && !cfg.skip.contains(&b.name)
                && !rule.skip_prefixes.iter().any(|p| b.name.starts_with(p))
        })
        .collect();
    let zone = |b: &Boundary, level: u8, parent: String, cells| {
        let name = cfg.rename.get(&b.name).unwrap_or(&b.name);
        let name = if level == 3 { &cfg.name } else { name };
        Zone {
            record: ZoneRecord {
                id: zone_id(&b.source_id),
                level,
                parent: Some(parent),
                names: BTreeMap::from([("es".into(), name.clone())]),
                country: Some(cfg.country.clone()),
                source: "admin".into(),
            },
            source_id: b.source_id.clone(),
            cells,
        }
    };

    // Ciudad.
    let wanted = plain(&cfg.name);
    let mut found = boundaries
        .iter()
        .filter(|b| rule.city.contains(&b.subtype) && plain(&b.name).starts_with(&wanted));
    let (Some(city_boundary), None) = (found.next(), found.next()) else {
        return Err(BuildError(format!(
            "{}: se esperaba un solo límite de ciudad",
            cfg.name
        )));
    };
    let city_cells = city_boundary.cells()?;
    let city_id = zone_id(&city_boundary.source_id);
    let mut zones = vec![zone(
        city_boundary,
        3,
        country_id(&cfg.country),
        city_cells.clone(),
    )];

    // Localidades: sin el límite urbano, que se llama como la ciudad, ni caseríos.
    for b in &boundaries {
        if rule.locality.contains(&b.subtype)
            && plain(&b.name) != wanted
            && b.km2() >= rule.min_locality_km2
            && city_cells.contains(&b.inner_cell()?)
        {
            let mut cells = b.cells()?;
            cells.retain(|c| city_cells.contains(c));
            zones.push(zone(b, 4, city_id.clone(), cells));
        }
    }
    let localities = zones.len() - 1;
    if localities != cfg.localities {
        let list: Vec<&str> = zones[1..]
            .iter()
            .filter_map(|z| z.record.names.get("es").map(String::as_str))
            .collect();
        return Err(BuildError(format!(
            "{}: se esperaban {} localidades y salen {localities}: {}",
            cfg.name,
            cfg.localities,
            list.join(", ")
        )));
    }
    let locality_of = owners(&zones, 1..zones.len());

    // Barrios.
    let first_barrio = zones.len();
    let mut barrios_without_cells = 0;
    for b in boundaries
        .iter()
        .filter(|b| rule.barrio.contains(&b.subtype))
    {
        let inner = b.inner_cell()?;
        if !city_cells.contains(&inner) {
            continue;
        }
        let mut cells = b.cells()?;
        cells.retain(|c| city_cells.contains(c));
        barrios_without_cells += usize::from(cells.is_empty());
        let parent = main_owner(&cells, &locality_of)
            .or_else(|| locality_of.get(&inner).copied())
            .map_or_else(|| city_id.clone(), |z| zones[z].record.id.clone());
        zones.push(zone(b, 5, parent, cells));
    }
    let barrios = zones.len() - first_barrio;
    let mut leaf = owners(&zones, first_barrio..zones.len());
    let cells_with_barrio = leaf.len();

    // Sectores de respaldo, agrupados por localidad para numerarlos.
    let mut sectors: BTreeMap<(usize, CellIndex), BTreeSet<CellIndex>> = BTreeMap::new();
    for cell in city_cells.iter().filter(|c| !leaf.contains_key(c)) {
        let parent = locality_of.get(cell).copied().unwrap_or(0);
        sectors
            .entry((parent, parent_cell(*cell, FALLBACK_RES)?))
            .or_default()
            .insert(*cell);
    }
    let fallback_sectors = sectors.len();
    let mut number = 0;
    let mut last_parent = None;
    for ((parent, r7), cells) in sectors {
        number = if last_parent == Some(parent) {
            number + 1
        } else {
            1
        };
        last_parent = Some(parent);
        let source_id = format!("h3r7:{r7}@{}", zones[parent].source_id);
        let base = zones[parent].record.names.get("es").cloned();
        let name = format!("{}, sector {number}", base.unwrap_or_default());
        leaf.extend(cells.iter().map(|c| (*c, zones.len())));
        zones.push(Zone {
            record: ZoneRecord {
                id: zone_id(&source_id),
                level: 5,
                parent: Some(zones[parent].record.id.clone()),
                names: BTreeMap::from([("es".into(), name)]),
                country: Some(cfg.country.clone()),
                source: "h3".into(),
            },
            source_id,
            cells,
        });
    }

    let stats = Stats {
        city_cells: city_cells.len(),
        localities,
        cells_without_locality: city_cells
            .iter()
            .filter(|c| !locality_of.contains_key(c))
            .count(),
        barrios,
        barrios_without_cells,
        cells_with_barrio,
        fallback_sectors,
    };
    Ok(BuiltCity { zones, leaf, stats })
}

/// Une la escalera y las ciudades en los archivos del catálogo, con su índice al final.
///
/// # Errors
/// Si dos zonas comparten identificador, falta un ancestro o algo no cabe en el formato.
pub fn catalog(
    version: u32,
    ladder: &[ZoneRecord],
    cities: &[BuiltCity],
    sources: Vec<Source>,
) -> Result<Vec<(String, Vec<u8>)>, BuildError> {
    let mut by_id: BTreeMap<&str, &ZoneRecord> = BTreeMap::new();
    for z in ladder.iter().chain(
        cities
            .iter()
            .flat_map(|c| c.zones.iter().map(|z| &z.record)),
    ) {
        if by_id.insert(&z.id, z).is_some() {
            return Err(BuildError(format!("identificador repetido: {}", z.id)));
        }
    }
    let ancestors = |z: &ZoneRecord| -> Result<Vec<ZoneRecord>, BuildError> {
        let mut chain = vec![z.clone()];
        let mut next = z.parent.as_deref();
        while let Some(id) = next {
            let up = by_id
                .get(id)
                .ok_or_else(|| BuildError(format!("{}: falta el padre {id}", z.id)))?;
            if up.level >= chain.last().map_or(u8::MAX, |c| c.level) {
                return Err(BuildError(format!(
                    "{id}: el padre no es de un nivel superior"
                )));
            }
            chain.push((*up).clone());
            next = up.parent.as_deref();
        }
        Ok(chain)
    };

    // Paquetes: las celdas de cada celda gruesa y las zonas que necesitan.
    let mut packs: BTreeMap<CellIndex, Vec<(CellIndex, &ZoneRecord)>> = BTreeMap::new();
    for c in cities {
        for (cell, z) in &c.leaf {
            packs
                .entry(parent_cell(*cell, PACK_RES)?)
                .or_default()
                .push((*cell, &c.zones[*z].record));
        }
    }
    let mut files = Vec::new();
    let mut all: Vec<&ZoneRecord> = by_id.values().copied().collect();
    for z in &all {
        ancestors(z)?;
    }
    all.sort_by(|a, b| (a.level, &a.id).cmp(&(b.level, &b.id)));
    files.push((
        CATALOG_FILE.to_owned(),
        serde_json::to_vec(&all).map_err(context(CATALOG_FILE))?,
    ));
    for (coarse, cells) in packs {
        let mut index: BTreeMap<String, u32> = BTreeMap::new();
        let mut records = Vec::new();
        let mut entries = Vec::with_capacity(cells.len());
        for (cell, z) in cells {
            if !index.contains_key(&z.id) {
                for record in ancestors(z)? {
                    if !index.contains_key(&record.id) {
                        let at = u32::try_from(records.len()).map_err(context("paquete"))?;
                        index.insert(record.id.clone(), at);
                        records.push(record);
                    }
                }
            }
            entries.push((u64::from(cell), index[&z.id]));
        }
        let name = format!("{coarse}.bin");
        let bytes = Pack::encode(&entries, &records).map_err(context(&name))?;
        files.push((name, bytes));
    }

    let manifest = Manifest {
        catalog: version,
        license: LICENSE.into(),
        sources,
        files: files.iter().map(|(n, b)| FileEntry::of(n, b)).collect(),
    };
    let mut bytes = serde_json::to_vec_pretty(&manifest).map_err(context(MANIFEST_FILE))?;
    bytes.push(b'\n');
    files.push((MANIFEST_FILE.to_owned(), bytes));
    Ok(files)
}
