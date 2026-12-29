//! Construye el catálogo de zonas.
//!
//! - `zone-pipeline build`: escribe `data/zones` y la huella en `crates/social-zones`.
//! - `zone-pipeline try <ciudad>`: solo esa ciudad, en `target/zones/try-<ciudad>`, para
//!   revisarla antes de añadirla a `catalog.json`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde::de::DeserializeOwned;
use social_zones::{MANIFEST_FILE, Manifest, Source};
use zone_pipeline::config::{City, Country, Official, Published, Rule};
use zone_pipeline::{BuildError, build, context};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read_text(path: &Path) -> Result<String, BuildError> {
    fs::read_to_string(path).map_err(context(&path.display().to_string()))
}

fn read_json<T: DeserializeOwned>(path: &str) -> Result<T, BuildError> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    serde_json::from_str(&read_text(&path)?).map_err(context(&path.display().to_string()))
}

fn build_city(slug: &str) -> Result<(City, build::BuiltCity), BuildError> {
    let cfg: City = read_json(&format!("cities/{slug}.json"))?;
    let rule: Rule = read_json(&format!("countries/{}.json", cfg.country))?;
    let input = root().join(format!("target/zones/{slug}.geojson"));
    if !input.exists() {
        return Err(BuildError(format!(
            "faltan los límites de {slug}: ejecuta «pnpm zones:fetch {slug}»"
        )));
    }
    let boundaries = read_text(&input)?;
    let built = if let Some(official) = &cfg.official {
        let geojson = read_official(official)?;
        let words = read_json(&format!("cities/{}", official.words))?;
        let data = build::OfficialData {
            geojson: &geojson,
            words: &words,
        };
        build::city(&cfg, &rule, &boundaries, Some(&data))?
    } else {
        build::city(&cfg, &rule, &boundaries, None)?
    };
    let stats = serde_json::to_string(&built.stats).map_err(context(slug))?;
    eprintln!("{}: {stats}", cfg.name);
    Ok((cfg, built))
}

/// Lee el archivo oficial, solo si es el que se revisó.
fn read_official(official: &Official) -> Result<String, BuildError> {
    let path = root().join("target/zones").join(&official.file);
    if !path.exists() {
        return Err(BuildError(format!(
            "falta target/zones/{}: descárgalo de {}",
            official.file, official.source.url
        )));
    }
    let text = read_text(&path)?;
    if Manifest::fingerprint(text.as_bytes()) != official.sha256 {
        return Err(BuildError(format!(
            "{}: no es el archivo revisado",
            official.file
        )));
    }
    Ok(text)
}

fn sources(overture: &str) -> Vec<Source> {
    let source = |name: &str, license: &str, url: &str, version: &str| Source {
        name: name.into(),
        license: license.into(),
        url: url.into(),
        version: version.into(),
    };
    vec![
        source(
            "© OpenStreetMap contributors, Overture Maps Foundation",
            "ODbL-1.0",
            "https://docs.overturemaps.org/attribution/",
            overture,
        ),
        source(
            "geoBoundaries",
            "CC-BY-4.0",
            "https://www.geoboundaries.org",
            overture,
        ),
        source(
            "Unicode CLDR",
            "Unicode-3.0",
            "https://cldr.unicode.org",
            "49.1.0",
        ),
    ]
}

fn run(slugs: &[String], version: u32, out: &Path) -> Result<String, BuildError> {
    let mut cities = Vec::new();
    let mut releases = Vec::new();
    let mut official = Vec::new();
    for slug in slugs {
        let (cfg, built) = build_city(slug)?;
        releases.push(cfg.overture);
        official.extend(cfg.official.map(|o| o.source));
        cities.push(built);
    }
    releases.sort();
    releases.dedup();
    let [release] = releases.as_slice() else {
        return Err(BuildError(
            "todas las ciudades deben usar la misma versión de Overture".into(),
        ));
    };
    let ladder = build::ladder(&read_json::<Vec<Country>>("data/countries.json")?)?;
    let mut sources = sources(release);
    sources.append(&mut official);
    let files = build::catalog(version, &ladder, &cities, sources)?;

    fs::create_dir_all(out).map_err(context("carpeta de salida"))?;
    // Los paquetes de una construcción anterior no se mezclan con esta.
    for entry in fs::read_dir(out).map_err(context("carpeta de salida"))? {
        let path = entry.map_err(context("carpeta de salida"))?.path();
        if path.extension().is_some_and(|e| e == "bin") {
            fs::remove_file(&path).map_err(context("paquete anterior"))?;
        }
    }
    let mut fingerprint = String::new();
    for (name, bytes) in files {
        eprintln!("  {name}: {} bytes", bytes.len());
        fs::write(out.join(&name), &bytes).map_err(context(&name))?;
        if name == MANIFEST_FILE {
            fingerprint = Manifest::fingerprint(&bytes);
        }
    }
    eprintln!("huella: {fingerprint}");
    Ok(fingerprint)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["build"] => read_json::<Published>("catalog.json").and_then(|p| {
            let fingerprint = run(&p.cities, p.catalog, &root().join("data/zones"))?;
            fs::write(
                root().join("crates/social-zones/src/fingerprint.txt"),
                format!("{fingerprint}\n"),
            )
            .map_err(context("huella"))
        }),
        ["try", slug] => run(
            &[(*slug).to_owned()],
            0,
            &root().join(format!("target/zones/try-{slug}")),
        )
        .map(|_| ()),
        _ => {
            eprintln!("uso: zone-pipeline build | try <ciudad>");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("zone-pipeline: {e}");
            ExitCode::FAILURE
        }
    }
}
