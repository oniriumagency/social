#!/usr/bin/env node
// Arranca o compila la web. Antes copia lo que sirve ella misma: el catálogo de zonas (los
// clientes lo comprueban con su huella, ADR-048) y las licencias que hay que incluir.
//   node scripts/web.mjs dev|build|start|typegen

import { spawn } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { parseEnv } from "node:util";

const web = join(dirname(fileURLToPath(import.meta.url)), "..");
const root = join(web, "../..");
const [action, ...rest] = process.argv.slice(2);

if (action === "dev" || action === "build") {
  const zones = join(root, "data/zones");
  const { catalog, files } = JSON.parse(readFileSync(join(zones, "manifest.json"), "utf8"));
  const packs = join(web, "public/v1/zones/packs");
  rmSync(packs, { recursive: true, force: true });
  mkdirSync(join(packs, String(catalog)), { recursive: true });
  for (const { name } of files) cpSync(join(zones, name), join(packs, String(catalog), name));

  const fromUi = createRequire(join(root, "packages/ui/package.json"));
  const font = dirname(fromUi.resolve("@fontsource-variable/familjen-grotesk/package.json"));
  writeFileSync(
    join(web, "public/licenses.txt"),
    [
      "Familjen Grotesk (la letra de la app)",
      readFileSync(join(font, "LICENSE"), "utf8").trim(),
      "Mapa de zonas: Open Database License 1.0 (ODbL-1.0)",
      readFileSync(join(root, "LICENSES/ODbL-1.0.txt"), "utf8").trim(),
      "Nombres de países del mapa: Unicode CLDR (Unicode-3.0)",
      readFileSync(join(root, "LICENSES/Unicode-3.0.txt"), "utf8").trim(),
      "",
    ].join("\n\n"),
  );
}

const next = createRequire(join(web, "package.json")).resolve("next/dist/bin/next");
// Sin telemetría de herramientas (CLAUDE.md §8).
const env = { ...process.env, NEXT_TELEMETRY_DISABLED: "1" };
// Del `.env` solo pasa lo de la web: ni la base de datos ni las rutas del nodo (I-10). Lo que ya
// está en el entorno manda.
const envFile = join(root, ".env");
if (action === "dev" && existsSync(envFile)) {
  for (const [name, value] of Object.entries(parseEnv(readFileSync(envFile, "utf8")))) {
    if (/^(NEXT_PUBLIC_SOCIAL|SOCIAL_WEB)_/.test(name) && value !== "") env[name] ??= value;
  }
}
// En desarrollo la web da paso a la entrada del nodo, que solo atiende a este equipo (ADR-042).
const host = action === "dev" ? ["--hostname", "localhost"] : [];
const child = spawn(process.execPath, [next, action, ...host, ...rest], {
  cwd: web,
  stdio: "inherit",
  env,
});
for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => child.kill(signal));
child.on("exit", (code) => process.exit(code ?? 1));
