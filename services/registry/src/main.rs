//! `social-node`: el nodo como un solo programa. Ver `docs/runbooks/nodo.md`.

use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    social_registry::app::run(&args, |name| std::env::var(name).ok()).await
}
