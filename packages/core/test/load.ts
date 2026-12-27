// Carga el núcleo WASM en Node desde el archivo generado.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { initCore } from "../src/index.ts";
import { loadMembership, type MembershipModule } from "../src/membership.ts";

export async function loadCoreInNode(): Promise<void> {
  await initCore(readWasm("social_core"));
}

export function loadMembershipInNode(): Promise<MembershipModule> {
  return loadMembership(readWasm("social_membership"));
}

function readWasm(name: string): Uint8Array<ArrayBuffer> {
  const url = new URL(`../src/generated/${name}_bg.wasm`, import.meta.url);
  return new Uint8Array(readFileSync(fileURLToPath(url)));
}

export function readVectors(name: string): string {
  return readFileSync(new URL(`../../../spec/vectors/${name}`, import.meta.url), "utf8");
}
