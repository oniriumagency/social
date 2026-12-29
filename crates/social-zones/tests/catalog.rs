//! El catálogo publicado en `data/zones` es el que espera el programa, y está completo.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use social_zones::{CATALOG_FILE, MANIFEST_FILE, Manifest, Pack, ZoneError, ZoneRecord};

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/zones")
}

fn read(name: &str) -> Vec<u8> {
    fs::read(dir().join(name)).unwrap()
}

fn published() -> (Manifest, Vec<ZoneRecord>) {
    let manifest = Manifest::verify(&read(MANIFEST_FILE)).unwrap();
    let zones = manifest.zones(&read(CATALOG_FILE)).unwrap();
    (manifest, zones)
}

#[test]
fn every_file_matches_the_index() {
    let (manifest, _) = published();
    for f in &manifest.files {
        manifest.check(&f.name, &read(&f.name)).unwrap();
    }
    let listed: BTreeSet<String> = manifest.files.iter().map(|f| f.name.clone()).collect();
    let packs: BTreeSet<String> = fs::read_dir(dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".bin"))
        .collect();
    assert!(packs.is_subset(&listed), "hay paquetes fuera del índice");
}

#[test]
fn the_program_carries_the_published_index() {
    assert_eq!(Manifest::bundled().unwrap(), published().0);
}

#[test]
fn zones_form_one_tree() {
    let (_, zones) = published();
    let by_id: BTreeMap<&str, &ZoneRecord> = zones.iter().map(|z| (z.id.as_str(), z)).collect();
    assert_eq!(by_id.len(), zones.len());
    for z in &zones {
        assert!(z.id.len() == 14 && z.id.starts_with("z_"), "{}", z.id);
        assert!(z.names.get("es").is_some_and(|n| !n.trim().is_empty()));
        match &z.parent {
            None => assert_eq!(z.level, 0),
            Some(p) => assert!(by_id[p.as_str()].level < z.level, "{}", z.id),
        }
        assert_eq!(z.country.is_some(), z.level >= 2);
    }
}

#[test]
fn packs_agree_with_the_catalog() {
    let (manifest, zones) = published();
    let by_id: BTreeMap<&str, &ZoneRecord> = zones.iter().map(|z| (z.id.as_str(), z)).collect();
    let mut seen = BTreeSet::new();
    for f in manifest.files.iter().filter(|f| f.name.ends_with(".bin")) {
        let pack = manifest.pack(&f.name, &read(&f.name)).unwrap();
        for cell in pack.cells() {
            assert!(seen.insert(*cell), "celda repetida entre paquetes");
            let mut zone = pack.find(*cell).unwrap();
            assert_eq!(zone.level, 5);
            loop {
                assert_eq!(by_id[zone.id.as_str()], zone);
                let Some(up) = &zone.parent else { break };
                zone = pack.zone(up).unwrap();
            }
        }
    }
    assert!(!seen.is_empty());
}

#[test]
fn a_changed_file_is_rejected() {
    let (manifest, _) = published();
    let mut index = read(MANIFEST_FILE);
    index.push(b' ');
    assert_eq!(Manifest::verify(&index).err(), Some(ZoneError::Fingerprint));
    let mut catalog = read(CATALOG_FILE);
    catalog.push(b' ');
    assert_eq!(
        manifest.zones(&catalog).err(),
        Some(ZoneError::FileMismatch)
    );
    let name = &manifest.files.last().unwrap().name;
    let mut pack = read(name);
    pack[30] ^= 1;
    assert_eq!(
        manifest.pack(name, &pack).err(),
        Some(ZoneError::FileMismatch)
    );
    assert_eq!(
        manifest.check("otro.bin", b"").err(),
        Some(ZoneError::FileMismatch)
    );
}

#[test]
fn malformed_packs_are_rejected() {
    let zone = ZoneRecord {
        id: "z_000000000000".into(),
        level: 5,
        parent: None,
        names: BTreeMap::from([("es".into(), "Prueba".into())]),
        country: None,
        source: "admin".into(),
    };
    let zones = [zone];
    let good = Pack::encode(&[(30, 0), (10, 0)], &zones).unwrap();
    let pack = Pack::parse(&good).unwrap();
    assert_eq!(pack.cells(), [10, 30]);
    assert_eq!(pack.find(20), None);
    // Celda repetida, zona que no existe, archivo cortado y longitudes imposibles.
    assert_eq!(
        Pack::encode(&[(10, 0), (10, 0)], &zones).err(),
        Some(ZoneError::Format)
    );
    assert_eq!(
        Pack::encode(&[(10, 1)], &zones).err(),
        Some(ZoneError::Format)
    );
    for n in 0..good.len() {
        assert_eq!(Pack::parse(&good[..n]).err(), Some(ZoneError::Format));
    }
    let mut huge = good;
    huge[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(Pack::parse(&huge).err(), Some(ZoneError::Format));
}
