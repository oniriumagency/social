use std::{io::Read, path::PathBuf};

use color_eyre::eyre::{eyre, Result, WrapErr};

fn main() -> Result<()> {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?);
    println!("cargo:rerun-if-changed=build.rs");

    for depth in semaphore_rs_depth_config::get_supported_depths() {
        for (directory, filename, variable) in [
            ("assets", "semaphore.arkzkey", "BUILD_RS_ARKZKEY_FILE"),
            ("graphs", "graph.bin", "BUILD_RS_GRAPH_FILE"),
        ] {
            let path = manifest_dir
                .join(directory)
                .join(depth.to_string())
                .join(filename);
            // Never fall back to a network download if a packaged artifact is missing.
            let path = path.canonicalize().wrap_err_with(|| {
                format!(
                    "Missing vendored Semaphore depth-{depth} artifact: {}",
                    path.display()
                )
            })?;
            println!("cargo:rerun-if-changed={}", path.display());
            println!("cargo:rustc-env={variable}_{depth}={}", path.display());
        }
    }

    // Changed by Social (ADR-041): on wasm32 the ProveKit artifacts are embedded uncompressed.
    if std::env::var_os("CARGO_FEATURE_PROVEKIT").is_some()
        && std::env::var("CARGO_CFG_TARGET_ARCH")? == "wasm32"
    {
        let out_dir = PathBuf::from(std::env::var("OUT_DIR")?);
        for name in ["semaphore.pkp", "semaphore.pkv"] {
            let path = manifest_dir.join("assets/30").join(name);
            println!("cargo:rerun-if-changed={}", path.display());
            std::fs::write(
                out_dir.join(format!("{name}.postcard")),
                decompress(&std::fs::read(&path)?)?,
            )?;
        }
    }

    Ok(())
}

/// Removes the header and the compression of a ProveKit file. `provekit_common::file` checks the
/// header when the same file is loaded natively.
fn decompress(file: &[u8]) -> Result<Vec<u8>> {
    const HEADER_SIZE: usize = 20;
    const ZSTD_MAGIC: [u8; 4] = [0x28, 0xb5, 0x2f, 0xfd];

    let data = file
        .get(HEADER_SIZE..)
        .ok_or_else(|| eyre!("truncated ProveKit file"))?;
    let mut out = Vec::new();
    if data.starts_with(&ZSTD_MAGIC) {
        zstd::Decoder::new(data)?.read_to_end(&mut out)?;
    } else {
        xz2::read::XzDecoder::new(data).read_to_end(&mut out)?;
    }
    Ok(out)
}
