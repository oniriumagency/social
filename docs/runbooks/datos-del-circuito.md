# Generar los datos del circuito

`third_party/semaphore-rs/assets/30/semaphore.pkp` y `semaphore.pkv` salen del circuito publicado, con el compilador de Noir 1.0.0 y ProveKit 1.2.1 (ADR-041). Con estos pasos cualquiera puede repetirlo y comprobar que obtiene los mismos bytes.

**No se cambian sin un ADR:** si cambian, cambian qué pruebas acepta la lista, y todos los nodos necesitan una versión nueva.

1. Crea un proyecto de Rust fuera del repositorio con este `Cargo.toml`:

   ```toml
   [package]
   name = "circuit-data"
   version = "0.0.0"
   edition = "2024"

   [dependencies]
   anyhow = "1"
   nargo = { package = "provekit_nargo", version = "=1.0.0" }
   nargo_toml = { package = "provekit_nargo_toml", version = "=1.0.0" }
   noirc_driver = { package = "provekit_noirc_driver", version = "=1.0.0" }
   provekit-common = "=1.2.1"
   provekit-r1cs-compiler = "=1.2.1"
   ```

2. Y este `src/main.rs`:

   ```rust
   use nargo::{
       insert_all_files_for_workspace_into_file_manager,
       ops::{check_program, compile_program, report_errors},
       parse_all,
   };
   use nargo_toml::{PackageSelection, get_package_manifest, resolve_workspace_from_toml};
   use noirc_driver::{CompileOptions, NOIR_ARTIFACT_VERSION_STRING};
   use provekit_common::{NoirProofScheme, Prover, Verifier, file::write};
   use provekit_r1cs_compiler::NoirProofSchemeBuilder;
   use std::{path::PathBuf, sync::Arc};
   fn main() -> anyhow::Result<()> {
       let a: Vec<PathBuf> = std::env::args_os().skip(1).map(Into::into).collect();
       let dir = std::fs::canonicalize(&a[0])?;
       let ws = resolve_workspace_from_toml(
           &get_package_manifest(&dir)?,
           PackageSelection::DefaultOrAll,
           Some(NOIR_ARTIFACT_VERSION_STRING.to_owned()),
       )?;
       let mut fm = ws.new_file_manager();
       insert_all_files_for_workspace_into_file_manager(&ws, &mut fm);
       let fm = Arc::new(fm);
       let parsed = Arc::new(parse_all(&fm));
       let opts = CompileOptions {
           deny_warnings: true,
           ..Default::default()
       };
       println!("noir {NOIR_ARTIFACT_VERSION_STRING}");
       for p in ws.into_iter().filter(|p| p.is_binary()) {
           let r = compile_program(&fm, &parsed, &ws, p, &opts, None);
           let prog = report_errors(r, &fm, &parsed, true, false)?;
           check_program(&prog).map_err(|e| anyhow::anyhow!("{e:?}"))?;
           let s = NoirProofScheme::from_program(prog.into())?;
           println!(
               "{} constraints/witnesses {:?} public {}",
               p.name,
               s.size(),
               s.r1cs.num_public_inputs
           );
           write(
               &Prover::from_noir_proof_scheme(s.clone()),
               &a[1].join("semaphore.pkp"),
           )?;
           write(
               &Verifier::from_noir_proof_scheme(s),
               &a[1].join("semaphore.pkv"),
           )?;
       }
       Ok(())
   }
   ```

3. Ejecuta `cargo run -- <repositorio>/third_party/semaphore-rs/noir/semaphore <carpeta de salida>`. Descarga la biblioteca `poseidon` v0.4.0 que pide el circuito. Una etiqueta de git se puede mover: comprueba que `git rev-parse HEAD` en `~/nargo/github.com/noir-lang/poseidon/v0.4.0` empieza por `e105cdd5`.
4. Compara el SHA-256 de los dos archivos:

   | Archivo | SHA-256 |
   | :-- | :-- |
   | `semaphore.pkp` | `a828d4a9282960448717a94b0c4767c55beec68e16f2ed538c327742bad39377` |
   | `semaphore.pkv` | `a93f73584a6dc133de204153d4b57057ec2940a2c370eee08eb2c276c0d5438b` |

   Si no coinciden, mira primero las dependencias indirectas: sin un `Cargo.lock`, Cargo elige las más nuevas y pueden variar.
