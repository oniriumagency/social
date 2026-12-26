//! Escribe `spec/openapi/gateway.json` (`pnpm spec:gen`), o con `--check` falla si no está
//! al día (`pnpm spec:check`).

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/openapi/gateway.json");
    let text = match social_gateway::openapi::document() {
        Ok(text) => text,
        Err(err) => {
            eprintln!("openapi: {err}");
            return ExitCode::FAILURE;
        }
    };
    if std::env::args().nth(1).as_deref() == Some("--check") {
        let current = std::fs::read_to_string(&path).unwrap_or_default();
        if current.replace("\r\n", "\n") == text {
            eprintln!("openapi: spec/openapi/gateway.json al día.");
            return ExitCode::SUCCESS;
        }
        eprintln!("openapi: spec/openapi/gateway.json no coincide. Ejecuta `pnpm spec:gen`.");
        return ExitCode::FAILURE;
    }
    if let Some(dir) = path.parent()
        && let Err(err) = std::fs::create_dir_all(dir)
    {
        eprintln!("openapi: {err}");
        return ExitCode::FAILURE;
    }
    if let Err(err) = std::fs::write(&path, text) {
        eprintln!("openapi: {err}");
        return ExitCode::FAILURE;
    }
    eprintln!("openapi: escrito spec/openapi/gateway.json");
    ExitCode::SUCCESS
}
