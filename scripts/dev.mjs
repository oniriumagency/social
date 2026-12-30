#!/usr/bin/env node
// `pnpm dev`: la pasarela y la web a la vez. Si una se detiene, se detiene la otra. El nodo de la
// lista se arranca aparte (docs/runbooks/nodo.md).

import { spawn } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const parts = [
  ["scripts/gateway.mjs", "serve"],
  ["apps/web/scripts/web.mjs", "dev"],
].map((args) => spawn(process.execPath, args, { cwd: root, stdio: "inherit" }));

for (const part of parts) {
  part.on("exit", (code) => {
    process.exitCode ||= code ?? 1;
    for (const other of parts) other.kill();
  });
}
// Ctrl+C ya llega a los dos: aquí solo se espera a que terminen.
process.on("SIGINT", () => undefined);
process.on("SIGTERM", () => {
  for (const part of parts) part.kill();
});
