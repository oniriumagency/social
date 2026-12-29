//! Las pruebas obligatorias de `docs/07` §8, salvo la del tráfico de red, que está en
//! `packages/app/test/browser-zones.mjs`. Los puntos son al azar o de una ciudad inventada en
//! medio del Atlántico.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::fmt::{Debug, Display};
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

use h3o::{CellIndex, LatLng, Resolution};
use proptest::prelude::*;
use social_zones::{
    Atlas, BARRIO, Coordinates, FileEntry, LOCALITY, Manifest, Pack, Resolved, ZoneError,
    ZoneRecord,
};
use static_assertions::assert_not_impl_any;

// Prueba 1: si alguien se lo pone, esto deja de compilar.
assert_not_impl_any!(
    Coordinates: serde::Serialize, Debug, Display, Clone, ToString, Into<String>, Into<Vec<u8>>
);

fn cell(lat: f64, lng: f64) -> CellIndex {
    LatLng::new(lat, lng).unwrap().to_cell(Resolution::Nine)
}

/// El catálogo publicado, con todos sus paquetes.
fn published() -> &'static Atlas {
    static ATLAS: OnceLock<Atlas> = OnceLock::new();
    ATLAS.get_or_init(|| {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/zones");
        let manifest = Manifest::bundled().unwrap();
        let names: Vec<String> = manifest.files.iter().map(|f| f.name.clone()).collect();
        let mut atlas = Atlas::new(manifest);
        for name in names.iter().filter(|n| n.ends_with(".bin")) {
            atlas.add(name, &fs::read(dir.join(name)).unwrap()).unwrap();
        }
        atlas
    })
}

fn zone(id: &str, level: u8, parent: Option<&str>) -> ZoneRecord {
    ZoneRecord {
        id: id.to_owned(),
        level,
        parent: parent.map(str::to_owned),
        names: BTreeMap::from([("es".to_owned(), id.to_owned())]),
        country: (level >= 2).then(|| "XX".to_owned()),
        source: "admin".to_owned(),
    }
}

/// Meridiano que separa las dos localidades de la ciudad inventada.
const BORDER: f64 = -29.9;
const LAT: f64 = 10.1;

/// Una ciudad con una localidad a cada lado de [`BORDER`], cada una con un barrio.
fn invented() -> (Atlas, String, Vec<u8>) {
    let zones = vec![
        zone("oeste-barrio", 5, Some("oeste")),
        zone("este-barrio", 5, Some("este")),
        zone("oeste", 4, Some("ciudad")),
        zone("este", 4, Some("ciudad")),
        zone("ciudad", 3, Some("pais")),
        zone("pais", 2, Some("continente")),
        zone("continente", 1, Some("global")),
        zone("global", 0, None),
    ];
    let center = cell(LAT, BORDER);
    let around: Vec<CellIndex> = center.grid_disk(30);
    let region = center.parent(Resolution::Three).unwrap();
    let entries: Vec<(u64, u32)> = around
        .into_iter()
        .filter(|c| c.parent(Resolution::Three) == Some(region))
        .map(|c| (u64::from(c), u32::from(LatLng::from(c).lng() >= BORDER)))
        .collect();
    let bytes = Pack::encode(&entries, &zones).unwrap();
    let name = format!("{region}.bin");
    let manifest = Manifest {
        catalog: 1,
        license: "ODbL-1.0".to_owned(),
        sources: vec![],
        files: vec![FileEntry::of(&name, &bytes)],
    };
    (Atlas::new(manifest), name, bytes)
}

fn invented_ready() -> Atlas {
    let (mut atlas, name, bytes) = invented();
    atlas.add(&name, &bytes).unwrap();
    atlas
}

fn at(atlas: &Atlas, lng: f64, precision: u8, current: Option<&str>) -> Resolved {
    let here = Coordinates::new(LAT, lng).unwrap();
    atlas.resolve(&here, precision, current, |_| true).unwrap()
}

/// Todas las zonas desde la de `precision` hacia arriba.
fn ladder(atlas: &Atlas, here: &Coordinates, precision: u8) -> Vec<ZoneRecord> {
    (0..=precision)
        .rev()
        .map(|p| atlas.resolve(here, p, None, |_| true).unwrap().chosen)
        .collect()
}

#[test]
fn a_region_is_downloaded_once_and_checked() {
    let (mut atlas, name, bytes) = invented();
    let here = Coordinates::new(LAT, BORDER).unwrap();
    assert_eq!(atlas.missing(&here), Some(name.clone()));
    let early = atlas.resolve(&here, LOCALITY, None, |_| true);
    assert_eq!(early, Err(ZoneError::PackNeeded));
    let mut changed = bytes.clone();
    changed[30] ^= 1;
    assert_eq!(atlas.add(&name, &changed), Err(ZoneError::FileMismatch));
    assert_eq!(atlas.add("otro.bin", &bytes), Err(ZoneError::FileMismatch));
    atlas.add(&name, &bytes).unwrap();
    assert_eq!(atlas.missing(&here), None);
    assert!(atlas.resolve(&here, LOCALITY, None, |_| true).is_ok());
}

#[test]
fn precision_chooses_the_level() {
    let atlas = invented_ready();
    let ids: Vec<String> = (0..=BARRIO)
        .rev()
        .map(|p| at(&atlas, BORDER + 0.02, p, None).chosen.id)
        .collect();
    let expected = [
        "este-barrio",
        "este",
        "ciudad",
        "pais",
        "continente",
        "global",
    ];
    assert_eq!(ids, expected);
    let here = Coordinates::new(LAT, BORDER).unwrap();
    let wrong = atlas.resolve(&here, 6, None, |_| true);
    assert_eq!(wrong, Err(ZoneError::Precision));
}

#[test]
fn bad_points_are_rejected_without_repeating_them() {
    for (lat, lng) in [
        (90.5, 0.0),
        (0.0, -180.5),
        (f64::NAN, 0.0),
        (0.0, f64::INFINITY),
    ] {
        let err = Coordinates::new(lat, lng).err().unwrap();
        assert_eq!(err.to_string(), "E_ZONES_COORDINATES");
    }
}

/// Prueba 4: quien va y viene sobre el límite cambia de zona como mucho una vez.
#[test]
fn walking_along_a_border_does_not_flicker() {
    let atlas = invented_ready();
    let changes = |span: f64, sticky: bool| {
        let mut current = at(&atlas, BORDER - 0.02, LOCALITY, None).chosen.id;
        let mut changes = 0;
        for step in 0..400_i32 {
            // Una onda que cruza el límite diez veces, sin alejarse más de `span` grados.
            let lng = BORDER + span * (f64::from(step) * 0.157).sin();
            let stay = sticky.then_some(current.as_str());
            let next = at(&atlas, lng, LOCALITY, stay).chosen.id;
            changes += u32::from(next != current);
            current = next;
        }
        changes
    };
    // Una celda mide unos 0,003 grados de ancho aquí.
    for span in [0.0005, 0.001, 0.002, 0.003] {
        assert!(changes(span, true) <= 1, "{span}");
    }
    // Sin la adherencia sí parpadea: la prueba mide algo.
    assert!(changes(0.003, false) > 10);
    // Quien de verdad se muda, cambia.
    let moved = at(&atlas, BORDER + 0.02, LOCALITY, Some("oeste"));
    assert_eq!(moved.chosen.id, "este");
}

/// Exactamente la regla R7: en la primera celda vecina se queda y en la segunda cambia.
#[test]
fn one_cell_in_stays_and_two_cells_in_changes() {
    let atlas = invented_ready();
    let west = |c: CellIndex| LatLng::from(c).lng() < BORDER;
    for c in cell(LAT, BORDER).grid_disk::<Vec<_>>(8) {
        if west(c) {
            continue;
        }
        let point = LatLng::from(c);
        let here = Coordinates::new(point.lat(), point.lng()).unwrap();
        let next = atlas
            .resolve(&here, LOCALITY, Some("oeste"), |_| true)
            .unwrap();
        let touches = c.grid_disk::<Vec<_>>(1).into_iter().any(west);
        assert_eq!(next.chosen.id == "oeste", touches);
    }
}

/// Prueba 5: con poca gente se publica la zona de arriba.
#[test]
fn small_zones_climb_until_there_are_enough_people() {
    let atlas = invented_ready();
    let here = Coordinates::new(LAT, BORDER + 0.02).unwrap();
    let public = |crowded: &[&str]| {
        let got = atlas
            .resolve(&here, BARRIO, None, |id| crowded.contains(&id))
            .unwrap();
        // La elegida no cambia: es la que hay que recordar.
        assert_eq!(got.chosen.id, "este-barrio");
        got.public.id
    };
    assert_eq!(public(&["este-barrio", "este"]), "este-barrio");
    assert_eq!(public(&["este", "ciudad"]), "este");
    assert_eq!(public(&["ciudad"]), "ciudad");
    // Que la vecina tenga gente no cuenta.
    assert_eq!(public(&["oeste", "oeste-barrio", "pais"]), "pais");
    // Sin datos de nadie, lo único seguro es la global.
    assert_eq!(public(&[]), "global");
}

#[test]
fn outside_the_catalog_there_are_unnamed_sectors() {
    let atlas = published();
    let here = Coordinates::new(LAT, BORDER).unwrap();
    assert_eq!(atlas.missing(&here), None);
    let levels: Vec<u8> = ladder(atlas, &here, BARRIO)
        .iter()
        .map(|z| z.level)
        .collect();
    assert_eq!(levels, [5, 3, 3, 0, 0, 0]);
    let barrio = atlas.resolve(&here, BARRIO, None, |_| false).unwrap();
    assert!(barrio.chosen.names.is_empty() && barrio.chosen.source == "h3");
    // De un sector así no se sabe si hay gente, así que no se publica.
    assert_eq!(barrio.public.level, 0);
    // Y la global es la misma del catálogo.
    let bogota = Coordinates::new(4.65, -74.08).unwrap();
    let global = atlas.resolve(&bogota, 0, None, |_| false).unwrap();
    assert_eq!(
        global.public,
        atlas.resolve(&bogota, 5, None, |_| false).unwrap().public
    );
    assert_eq!(global.public.id, barrio.public.id);
}

fn check_ladder(lat: f64, lng: f64) {
    let atlas = published();
    let here = Coordinates::new(lat, lng).unwrap();
    assert_eq!(atlas.missing(&here), None);
    // Prueba 3: cada zona es la misma de abajo o su madre, hasta la global.
    let steps = ladder(atlas, &here, BARRIO);
    for pair in steps.windows(2) {
        assert!(pair[0] == pair[1] || pair[0].parent.as_deref() == Some(&pair[1].id));
    }
    assert_eq!(steps[5].level, 0);
    assert!(steps[5].parent.is_none());
}

proptest! {
    #[test]
    fn climbing_always_reaches_an_ancestor(lat in -90.0..=90.0_f64, lng in -180.0..=180.0_f64) {
        check_ladder(lat, lng);
    }

    #[test]
    fn climbing_works_inside_the_catalog(lat in 3.7..4.9_f64, lng in -74.5..-73.9_f64) {
        check_ladder(lat, lng);
    }

    /// La zona resuelta contiene al punto: una de sus celdas, según el paquete, está encima.
    #[test]
    fn the_zone_contains_the_point(lat in 4.45..4.83_f64, lng in -74.22..-74.0_f64) {
        let atlas = published();
        let here = Coordinates::new(lat, lng).unwrap();
        let got = atlas.resolve(&here, BARRIO, None, |_| true).unwrap().chosen;
        if got.names.is_empty() {
            return Ok(()); // Fuera de Bogotá.
        }
        let point = LatLng::new(lat, lng).unwrap();
        let near = zone_cells(&got.id)
            .iter()
            .map(|c| LatLng::from(*c).distance_m(point))
            .fold(f64::INFINITY, f64::min);
        // El radio de una celda de resolución 9 no llega a 250 m.
        prop_assert!(near < 250.0);
    }

    /// Fuera del catálogo, el sector también contiene al punto.
    #[test]
    fn a_sector_contains_the_point(lat in 9.0..11.0_f64, lng in -31.0..-29.0_f64) {
        let here = Coordinates::new(lat, lng).unwrap();
        let got = published().resolve(&here, BARRIO, None, |_| true).unwrap().chosen;
        let sector = cell(lat, lng).parent(Resolution::Seven).unwrap();
        prop_assert_eq!(got.id, social_zones::zone_id(&format!("h3r7:{sector}")));
        let point = LatLng::new(lat, lng).unwrap();
        // El radio de una celda de resolución 7 ronda los 1,4 km.
        prop_assert!(LatLng::from(sector).distance_km(point) < 1.8);
    }
}

/// Celdas de un barrio, leídas de los paquetes sin pasar por [`Atlas`].
fn zone_cells(id: &str) -> &'static [CellIndex] {
    static CELLS: OnceLock<BTreeMap<String, Vec<CellIndex>>> = OnceLock::new();
    let all = CELLS.get_or_init(|| {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/zones");
        let mut all: BTreeMap<String, Vec<CellIndex>> = BTreeMap::new();
        for file in fs::read_dir(dir).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_none_or(|e| e != "bin") {
                continue;
            }
            let pack = Pack::parse(&fs::read(path).unwrap()).unwrap();
            for c in pack.cells() {
                let id = pack.find(*c).unwrap().id.clone();
                all.entry(id)
                    .or_default()
                    .push(CellIndex::try_from(*c).unwrap());
            }
        }
        all
    });
    &all[id]
}
