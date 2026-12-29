//! Archivos de configuración del catálogo.

use std::collections::BTreeMap;

use serde::Deserialize;

/// Qué se publica (`catalog.json`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Published {
    /// Versión del catálogo.
    pub catalog: u32,
    /// Ciudades incluidas.
    pub cities: Vec<String>,
}

/// País de la escalera (`data/countries.json`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Country {
    /// Código ISO 3166-1 de dos letras.
    pub code: String,
    /// `AF`, `AN`, `AS`, `EU`, `NA`, `OC` o `SA`.
    pub continent: String,
    /// Nombre en español.
    pub es: String,
    /// Nombre en inglés.
    pub en: String,
}

/// Regla de un país: Overture no usa el mismo tipo de límite en todos.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// Tipos que hacen de ciudad.
    pub city: Vec<String>,
    /// Tipos que hacen de localidad.
    pub locality: Vec<String>,
    /// Tipos que hacen de barrio.
    pub barrio: Vec<String>,
    /// Una localidad más pequeña es en realidad un caserío o un barrio.
    pub min_locality_km2: f64,
    /// Prefijos de nombres que no son zonas de feed (divisiones de planeamiento).
    #[serde(default)]
    pub skip_prefixes: Vec<String>,
}

/// Ciudad.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct City {
    /// Nombre de uso común.
    pub name: String,
    /// País.
    pub country: String,
    /// Versión de Overture.
    pub overture: String,
    /// Rectángulo de descarga: oeste, sur, este, norte.
    pub bbox: [f64; 4],
    /// Localidades oficiales. Si no salen estas, la construcción falla.
    pub localities: usize,
    /// Límites que se descartan por su nombre.
    #[serde(default)]
    pub skip: Vec<String>,
    /// Correcciones de nombres.
    #[serde(default)]
    pub rename: BTreeMap<String, String>,
}
