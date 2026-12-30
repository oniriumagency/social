#!/usr/bin/env node
// Órdenes de la pasarela y su base de datos (docs/11 §3, F1-T02).
//   node scripts/gateway.mjs serve   arranca la pasarela (exige el esquema al día)
//   pnpm db:migrate          aplica las migraciones pendientes
//   pnpm db:zones            carga el catálogo de zonas de data/zones
//   pnpm db:prepare          regenera services/gateway/.sqlx, los datos con los que las
//                            consultas se verifican al compilar sin base de datos
//   pnpm db:prepare --check  falla si services/gateway/.sqlx no coincide con el código
//
// Si existe `.env`, se carga en el entorno del proceso hijo (DATABASE_URL y SOCIAL_*); una
// variable ya definida en el entorno manda. Nunca se imprime ningún valor (I-10).
// db:prepare aplica antes las migraciones a la base de DATABASE_URL.

import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readdirSync, readFileSync, renameSync, rmSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const isWindows = process.platform === "win32";
const envFile = join(root, ".env");
const cacheDir = join(root, "services", "gateway", ".sqlx");

const [action, ...rest] = process.argv.slice(2).filter((a) => a !== "--");
const ACTIONS = ["serve", "migrate", "zones", "prepare"];
if (!ACTIONS.includes(action)) {
  console.error(`gateway: acción desconocida "${action}". Acciones: ${ACTIONS.join(", ")}`);
  process.exit(2);
}
const check = rest.includes("--check");

// process.loadEnvFile no pisa variables ya definidas.
if (existsSync(envFile)) {
  process.loadEnvFile(envFile);
}
const env = { ...process.env, TURBO_TELEMETRY_DISABLED: "1", DO_NOT_TRACK: "1" };

function run(program, args, extraEnv = {}) {
  console.log(`\n▶ ${program} ${args.join(" ")}`);
  const result = spawnSync(program, args, {
    cwd: root,
    stdio: "inherit",
    shell: isWindows,
    env: { ...env, ...extraEnv },
  });
  if (result.error) {
    console.error(`gateway: no se pudo ejecutar "${program}": ${result.error.message}`);
    process.exit(1);
  }
  if (result.status !== 0) {
    process.exit(result.status ?? 1);
  }
}

function requireDatabaseUrl() {
  if (!env.DATABASE_URL) {
    console.error(
      "gateway: falta DATABASE_URL. Copia la línea de .env.example a tu .env y levanta la base con «pnpm dev:infra».",
    );
    process.exit(1);
  }
}

const gateway = ["run", "--locked", "-p", "social-gateway", "--"];

if (action === "serve") {
  requireDatabaseUrl();
  run("cargo", gateway);
} else if (action === "migrate") {
  requireDatabaseUrl();
  run("cargo", [...gateway, "migrate"]);
} else if (action === "zones") {
  requireDatabaseUrl();
  run("cargo", [...gateway, "zones", "data/zones"]);
} else {
  requireDatabaseUrl();
  run("cargo", [...gateway, "migrate"]);
  // Las macros de sqlx solo escriben los datos cuando compilan contra la base, así que se
  // fuerza a recompilar la pasarela y sus pruebas.
  run("cargo", ["clean", "--locked", "-p", "social-gateway"]);
  // Dentro de target/ para poder renombrarla sin cruzar sistemas de archivos.
  const outDir = mkdtempSync(join(root, "target", "sqlx-prepare-"));
  run("cargo", ["check", "--locked", "-p", "social-gateway", "--all-targets"], {
    SQLX_OFFLINE: "false",
    SQLX_OFFLINE_DIR: outDir,
  });
  if (check) {
    const diff = compareDirs(cacheDir, outDir);
    rmSync(outDir, { recursive: true, force: true });
    if (diff.length > 0) {
      console.error("\n✖ db:prepare: services/gateway/.sqlx no coincide con las consultas:");
      for (const line of diff) console.error(`  ${line}`);
      console.error("Ejecuta «pnpm db:prepare» y sube el resultado.");
      process.exit(1);
    }
    console.log("\n✔ db:prepare: services/gateway/.sqlx al día.");
  } else {
    rmSync(cacheDir, { recursive: true, force: true });
    renameSync(outDir, cacheDir);
    console.log("\n✔ db:prepare: services/gateway/.sqlx regenerado.");
  }
}

function listJson(dir) {
  return existsSync(dir)
    ? readdirSync(dir)
        .filter((f) => f.endsWith(".json"))
        .sort()
    : [];
}

function compareDirs(expected, actual) {
  const a = listJson(expected);
  const b = listJson(actual);
  const diff = [];
  for (const f of a) if (!b.includes(f)) diff.push(`sobra ${f}`);
  for (const f of b) {
    if (!a.includes(f)) diff.push(`falta ${f}`);
    else if (readFileSync(join(expected, f), "utf8") !== readFileSync(join(actual, f), "utf8")) {
      diff.push(`cambió ${f}`);
    }
  }
  return diff;
}
