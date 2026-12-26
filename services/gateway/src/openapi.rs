//! Descripción OpenAPI de la pasarela, sacada de sus rutas (`docs/06` §6). De ella salen los
//! tipos del cliente (`packages/app`).

use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(info(
    title = "Pasarela de Social",
    description = "API v1 (docs/06 §6). Generada desde services/gateway: no se edita a mano.",
    // La de la API, no la del programa: así no cambia con cada versión.
    version = "1",
    license(name = "AGPL-3.0-only", identifier = "AGPL-3.0-only"),
))]
struct Description;

/// El documento, en JSON con sangría. Es el contenido de `spec/openapi/gateway.json`.
///
/// # Errors
/// Si no se puede escribir como JSON.
pub fn document() -> Result<String, serde_json::Error> {
    let mut api = Description::openapi();
    api.merge(crate::server::routes().into_openapi());
    // Por `Value`, para que las claves salgan siempre en el mismo orden.
    let value = serde_json::to_value(api)?;
    serde_json::to_string_pretty(&value).map(|text| text + "\n")
}
