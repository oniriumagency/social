//! Ciudad inventada, con límites rectangulares en medio del Atlántico.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;

use h3o::{CellIndex, LatLng, Resolution};
use serde_json::{Value, json};
use social_zones::{CATALOG_FILE, MANIFEST_FILE, Manifest, Pack, ZoneRecord};
use zone_pipeline::build::{self, OfficialData, zone_id};
use zone_pipeline::config::{City, Country, Rule};

/// Rectángulo en grados: oeste, sur, este, norte.
fn boundary(id: &str, subtype: &str, name: &str, [w, s, e, n]: [f64; 4]) -> Value {
    json!({
        "type": "Feature",
        "geometry": {"type": "Polygon", "coordinates": [[[w, s], [e, s], [e, n], [w, n], [w, s]]]},
        "properties": {"division_id": id, "subtype": subtype, "name": name},
    })
}

fn boundaries() -> Vec<Value> {
    vec![
        boundary("c", "county", "Prueba", [-30.0, 10.0, -29.8, 10.2]),
        // El límite urbano se llama como la ciudad: no es una localidad.
        boundary("u", "locality", "Prueba", [-29.95, 10.05, -29.85, 10.15]),
        boundary("oeste", "locality", "Oeste", [-30.0, 10.0, -29.9, 10.2]),
        boundary("este", "macrohood", "Este", [-29.9, 10.0, -29.82, 10.2]),
        // Un caserío y otra ciudad quedan fuera.
        boundary(
            "caserio",
            "locality",
            "Caserío",
            [-29.95, 10.05, -29.945, 10.055],
        ),
        boundary("vecina", "locality", "Vecina", [-29.7, 10.0, -29.6, 10.2]),
        boundary(
            "grande",
            "neighborhood",
            "Grande",
            [-29.99, 10.01, -29.95, 10.05],
        ),
        boundary(
            "chico",
            "neighborhood",
            "Chico",
            [-29.98, 10.02, -29.97, 10.03],
        ),
        boundary(
            "mini",
            "neighborhood",
            "Mini",
            [-29.8801, 10.1, -29.88, 10.1001],
        ),
        boundary(
            "plan",
            "neighborhood",
            "UPZ Plan",
            [-29.99, 10.1, -29.95, 10.15],
        ),
    ]
}

fn city_config(localities: usize) -> City {
    serde_json::from_value(json!({
        "name": "Prueba", "country": "CO", "overture": "x", "bbox": [-30.0, 10.0, -29.8, 10.2],
        "localities": localities, "rename": {"Chico": "Chicó"},
    }))
    .unwrap()
}

fn rule() -> Rule {
    serde_json::from_value(json!({
        "city": ["county"], "locality": ["locality", "macrohood"], "barrio": ["neighborhood"],
        "min_locality_km2": 1, "skip_prefixes": ["UPZ"],
    }))
    .unwrap()
}

fn geojson(features: &[Value]) -> String {
    json!({"type": "FeatureCollection", "features": features}).to_string()
}

fn ladder() -> Vec<ZoneRecord> {
    let co = Country {
        code: "CO".into(),
        continent: "SA".into(),
        es: "Colombia".into(),
        en: "Colombia".into(),
    };
    build::ladder(&[co]).unwrap()
}

fn files() -> BTreeMap<String, Vec<u8>> {
    let city = build::city(&city_config(2), &rule(), &geojson(&boundaries()), None).unwrap();
    build::catalog(7, &ladder(), &[city], vec![])
        .unwrap()
        .into_iter()
        .collect()
}

fn packs(files: &BTreeMap<String, Vec<u8>>) -> Vec<Pack> {
    files
        .iter()
        .filter(|(n, _)| n.ends_with(".bin"))
        .map(|(_, b)| Pack::parse(b).unwrap())
        .collect()
}

/// Nombres de la zona de un punto y de todos sus ancestros.
fn resolve(packs: &[Pack], lat: f64, lng: f64) -> Vec<String> {
    let cell = LatLng::new(lat, lng).unwrap().to_cell(Resolution::Nine);
    let (pack, leaf) = packs
        .iter()
        .find_map(|p| p.find(u64::from(cell)).map(|z| (p, z)))
        .unwrap();
    let mut out = vec![leaf.names["es"].clone()];
    let mut up = leaf.parent.clone();
    while let Some(id) = up {
        let z = pack.zone(&id).unwrap();
        out.push(z.names["es"].clone());
        up = z.parent.clone();
    }
    out
}

#[test]
fn resolves_every_level() {
    let packs = packs(&files());
    let above = ["Prueba", "Colombia", "América del Sur", "Global"];
    let with = |leaf: &[&str]| -> Vec<String> {
        leaf.iter().chain(&above).map(ToString::to_string).collect()
    };
    assert_eq!(resolve(&packs, 10.045, -29.96), with(&["Grande", "Oeste"]));
    // Dentro de otro barrio gana el más pequeño, con el nombre corregido.
    assert_eq!(resolve(&packs, 10.025, -29.975), with(&["Chicó", "Oeste"]));
    // Sin barrio, sector de respaldo de su localidad.
    let sector = resolve(&packs, 10.15, -29.85);
    assert!(sector[0].starts_with("Este, sector "), "{sector:?}");
    assert_eq!(sector[1..], with(&["Este"]));
    // Fuera de toda localidad, el sector cuelga de la ciudad.
    let edge = resolve(&packs, 10.1, -29.805);
    assert!(edge[0].starts_with("Prueba, sector "), "{edge:?}");
    assert_eq!(edge[1..], with(&[]));
}

#[test]
fn every_cell_belongs_to_one_zone() {
    let city = build::city(&city_config(2), &rule(), &geojson(&boundaries()), None).unwrap();
    let packs = packs(&files());
    let mut cells: Vec<u64> = packs.iter().flat_map(|p| p.cells().to_vec()).collect();
    assert_eq!(cells.len(), city.stats.city_cells);
    cells.sort_unstable();
    cells.dedup();
    assert_eq!(cells.len(), city.stats.city_cells);
    assert!(
        cells
            .iter()
            .all(|c| CellIndex::try_from(*c).is_ok_and(|c| c.resolution() == Resolution::Nine))
    );
}

#[test]
fn a_barrio_too_small_for_a_cell_keeps_its_locality() {
    let files = files();
    let manifest_bytes = &files[MANIFEST_FILE];
    let manifest =
        Manifest::verify_with(manifest_bytes, &Manifest::fingerprint(manifest_bytes)).unwrap();
    let zones = manifest.zones(&files[CATALOG_FILE]).unwrap();
    let mini = zones.iter().find(|z| z.names["es"] == "Mini").unwrap();
    assert_eq!(mini.parent, Some(zone_id("overture:este")));
    for name in ["Caserío", "Vecina", "UPZ Plan"] {
        assert!(zones.iter().all(|z| z.names["es"] != name), "{name}");
    }
}

#[test]
fn the_result_is_reproducible() {
    let mut reversed = boundaries();
    reversed.reverse();
    let city = build::city(&city_config(2), &rule(), &geojson(&reversed), None).unwrap();
    let again: BTreeMap<_, _> = build::catalog(7, &ladder(), &[city], vec![])
        .unwrap()
        .into_iter()
        .collect();
    assert_eq!(files(), again);
}

#[test]
fn unexpected_localities_stop_the_build() {
    let err = build::city(&city_config(3), &rule(), &geojson(&boundaries()), None)
        .err()
        .unwrap();
    assert!(
        err.0.contains("se esperaban 3 localidades y salen 2"),
        "{err}"
    );
    let without_city = geojson(&boundaries()[1..]);
    assert!(build::city(&city_config(2), &rule(), &without_city, None).is_err());
}

#[test]
fn country_table_is_complete() {
    let countries: Vec<Country> =
        serde_json::from_str(include_str!("../data/countries.json")).unwrap();
    // Los 249 códigos de ISO 3166-1 y Kosovo, que usa un código reservado (XK).
    assert_eq!(countries.len(), 250);
    let zones = build::ladder(&countries).unwrap();
    assert_eq!(zones.len(), 1 + 7 + 250);
}

fn sector(code: &str, name: &str, [w, s, e, n]: [f64; 4]) -> Value {
    json!({
        "type": "Feature",
        "geometry": {"type": "Polygon", "coordinates": [[[w, s], [e, s], [e, n], [w, n], [w, s]]]},
        "properties": {"CODIGO": code, "NOMBRE": name},
    })
}

#[test]
fn official_barrios_replace_the_others() {
    let mut cfg = city_config(2);
    cfg.official = Some(
        serde_json::from_value(json!({
            "file": "x", "sha256": "x", "code": "CODIGO", "name": "NOMBRE",
            "id_prefix": "oficial:", "words": "x",
            "source": {"name": "x", "license": "x", "url": "x", "version": "x"},
        }))
        .unwrap(),
    );
    let sectors = geojson(&[
        // Dos trozos pegados son un barrio; el tercero, lejos, es otro.
        sector("3", "EL JARDIN", [-29.96, 10.01, -29.94, 10.03]),
        sector("2", "EL JARDIN", [-29.98, 10.01, -29.96, 10.03]),
        sector("9", "EL JARDIN", [-29.98, 10.15, -29.96, 10.17]),
        // En otra localidad el nombre se puede repetir.
        sector("5", "EL JARDIN", [-29.88, 10.01, -29.86, 10.03]),
        sector("7", "FUERA", [-29.7, 10.01, -29.68, 10.03]),
    ]);
    let words = BTreeMap::from([("JARDIN".to_owned(), "Jardín".to_owned())]);
    let data = OfficialData {
        geojson: &sectors,
        words: &words,
    };
    let base = geojson(&boundaries());
    let built = build::city(&cfg, &rule(), &base, Some(&data)).unwrap();
    assert_eq!(built.stats.barrios, 3);
    let files = build::catalog(7, &ladder(), &[built], vec![])
        .unwrap()
        .into_iter()
        .collect();
    let packs = packs(&files);
    let at = |lat, lng| resolve(&packs, lat, lng)[..2].to_vec();
    assert_eq!(at(10.02, -29.97), ["El Jardín", "Oeste"]);
    assert_eq!(at(10.02, -29.95), ["El Jardín", "Oeste"]);
    assert_eq!(at(10.16, -29.97), ["El Jardín (2)", "Oeste"]);
    assert_eq!(at(10.02, -29.87), ["El Jardín", "Este"]);
    let ids: Vec<&str> = packs
        .iter()
        .filter_map(|p| p.zone(&zone_id("oficial:2")))
        .map(|z| z.names["es"].as_str())
        .collect();
    assert!(ids.contains(&"El Jardín"));
    // Sin el archivo oficial no se construye con los de Overture sin avisar.
    assert!(build::city(&cfg, &rule(), &base, None).is_err());
}

#[test]
fn official_names_are_spelled() {
    let words = BTreeMap::from([
        ("JARDIN".to_owned(), "Jardín".to_owned()),
        ("PENA".to_owned(), "Peña".to_owned()),
    ]);
    for (raw, good) in [
        ("JARDIN DE LA PENA II", "Jardín de la Peña II"),
        ("LA PEÑA", "La Peña"),
        ("El UVAL I", "El Uval I"),
        ("JUAN REY (LA PAZ)", "Juan Rey (La Paz)"),
        ("SALITRE NOR-ORIENTAL", "Salitre Nor-Oriental"),
        ("TIMIZA B", "Timiza B"),
        ("BOSA 37", "Bosa 37"),
        ("JUAN XXIII", "Juan XXIII"),
    ] {
        assert_eq!(build::spell(raw, &words), good);
    }
}
