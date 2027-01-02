import { readFile } from "node:fs/promises";
import { join } from "node:path";

import { initCore } from "@social/core";

/**
 * Un archivo del repositorio. La web arranca siempre en su carpeta (`scripts/web.mjs`), y Next
 * cambiaría una dirección relativa a este archivo por la que ve el navegador.
 */
export const repoFile = (path: string) =>
  join(/* turbopackIgnore: true */ process.cwd(), "../..", path);

let core: Promise<void> | undefined;

/** El núcleo se lee del disco una vez. Si falla, la siguiente petición lo vuelve a intentar. */
export function loadCore(): Promise<void> {
  core ??= readFile(repoFile("packages/core/src/generated/social_core_bg.wasm"))
    .then((bytes) => initCore(new Uint8Array(bytes)))
    .catch((err: unknown) => {
      core = undefined;
      throw err;
    });
  return core;
}
