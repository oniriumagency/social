#!/usr/bin/env node
// Comprueba que las copias de `third_party/` son lo que publicó su autor, salvo los archivos
// que declaramos cambiados u omitidos (ADR-041). cargo descarga el paquete de crates.io y
// comprueba su suma; aquí se compara con la fijada abajo. Se ejecuta con `pnpm check:supply`.

import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

// `changed` fija el contenido revisado de cada archivo cambiado, con el identificador que le da
// git (`git hash-object --no-filters <archivo>`): tocarlo obliga a actualizarlo aquí.
const COPIES = [
  {
    name: "semaphore-rs",
    version: "0.6.2",
    // La misma que publica el índice de crates.io.
    sha256: "4c9e72af268b9388daf82fb043fa63c386e7f0e88d6ec770ec0287d86cdb69a6",
    changed: {
      "Cargo.toml": "7f9ca33eb6f39c1c6d843f92cfdbd811aa89f6d0",
      // Generados de nuevo para ProveKit 1.2.1.
      "assets/30/semaphore.pkp": "18d2bd3949484cd2c646b8c72557a8eb1a70b771",
      "assets/30/semaphore.pkv": "11cd2e92b23660dbf3d97a51e6d8dd890afa4495",
      "build.rs": "145a52c2f17f843d601b3f2a091f84cd4e5b38f4",
      "src/provekit/circuit.rs": "71161ef8f02d77b106805f1f9cca6a0a230baae7",
    },
    // Profundidades del árbol que no usamos.
    omitted: ["assets/16/", "assets/20/", "graphs/16/", "graphs/20/"],
  },
  {
    name: "provekit-whir",
    version: "0.3.0",
    sha256: "aa307557f74f40d83a3bf638f83a1a779ba6a5384eb6d3dad4220f3509f21e80",
    changed: { "Cargo.toml": "d8423e6539d5cf074bbe4d2f894aaf3edc4442da" },
    omitted: [],
  },
];

/** Rutas de los archivos de `dir`, con `/`. `cargo vendor` no trae los `.gitignore`. */
function list(dir) {
  return readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((e) => !e.isDirectory())
    .map((e) =>
      join(e.parentPath, e.name)
        .slice(dir.length + 1)
        .replaceAll("\\", "/"),
    )
    .filter((path) => path !== ".cargo-checksum.json"); // Lo añade `cargo vendor`.
}

/** Deja en `temp` el paquete publicado y devuelve su carpeta. */
function download(temp, { name, version, sha256 }) {
  const manifest = join(temp, "Cargo.toml");
  const vendor = join(temp, "vendor");
  mkdirSync(join(temp, "src"));
  writeFileSync(join(temp, "src", "lib.rs"), "");
  writeFileSync(
    manifest,
    `[package]\nname = "copia"\nversion = "0.0.0"\nedition = "2024"\n[workspace]\n` +
      `[dependencies]\n${name} = { version = "=${version}", default-features = false }\n`,
  );
  const args = ["vendor", "--quiet", "--versioned-dirs", "--manifest-path", manifest, vendor];
  const run = spawnSync("cargo", args, { cwd: root, stdio: ["ignore", "ignore", "inherit"] });
  if (run.status !== 0) throw new Error(`cargo vendor falló con ${name} ${version}`);
  const dir = join(vendor, `${name}-${version}`);
  const checksum = JSON.parse(readFileSync(join(dir, ".cargo-checksum.json"), "utf8")).package;
  if (checksum !== sha256) throw new Error(`${name} ${version} no tiene la suma esperada`);
  return dir;
}

const problems = [];
for (const copy of COPIES) {
  const { name, version, changed, omitted } = copy;
  const temp = mkdtempSync(join(tmpdir(), "third-party-"));
  try {
    const theirs = download(temp, copy);
    const dir = join(root, "third_party", name);
    const ours = new Set(list(dir));
    const published = list(theirs);
    for (const path of published) {
      if (!ours.has(path)) {
        if (!omitted.some((prefix) => path.startsWith(prefix))) {
          problems.push(`${name}: falta ${path}`);
        }
      } else if (
        !(path in changed) &&
        !readFileSync(join(dir, path)).equals(readFileSync(join(theirs, path)))
      ) {
        problems.push(`${name}: ${path} no es el publicado`);
      }
      ours.delete(path);
    }
    for (const [path, id] of Object.entries(changed)) {
      const args = ["hash-object", "--no-filters", join(dir, path)];
      const run = spawnSync("git", args, { cwd: root, encoding: "utf8" });
      if (run.stdout?.trim() !== id) problems.push(`${name}: ${path} no es el revisado`);
    }
    for (const path of ours) problems.push(`${name}: ${path} no está en lo publicado`);
    console.log(
      `${name} ${version}: ${published.length} archivos; cambiados: ${Object.keys(changed).join(", ")}`,
    );
  } catch (error) {
    problems.push(error.message);
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
}
if (problems.length > 0) {
  console.error(`check-third-party:\n  ${problems.join("\n  ")}`);
  process.exit(1);
}
