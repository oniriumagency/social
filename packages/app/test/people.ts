// Personas inventadas, con sus llaves en la memoria de la prueba y su cuenta en la lista con la
// firma de un testigo inventado. Antes hay que llamar a `initCore`.
import { readFileSync } from "node:fs";

import { initSync, testListing, testWitness } from "../../core/src/generated/social_testing.js";
import { createKeyring, type Keyring } from "../src/keyring.ts";
import type { StoredKeys } from "../src/keystore.ts";

const wasm = new URL("../../core/src/generated/social_testing_bg.wasm", import.meta.url);
initSync({ module: readFileSync(wasm) });

/** El único testigo en el que confía la app de la prueba. */
export const witnesses = [testWitness()];

const DAY = 86_400;

export interface Person {
  keyring: Keyring;
  phrase: string;
  account: string;
  /** El permiso de su navegador, desde `at`. */
  grant: string;
  /** Su cuenta en la lista, desde la hora fija anterior a `at`. */
  entry: string;
}

/** Alguien de nivel 2, desde `at` (en segundos): si no se dice, desde ayer. */
export async function person(at = Math.floor(Date.now() / 1000) - DAY): Promise<Person> {
  let keys: StoredKeys | undefined;
  const keep = (next: StoredKeys | undefined) => {
    keys = next;
    return Promise.resolve();
  };
  const store = {
    load: () => Promise.resolve(keys),
    add: keep,
    save: keep,
    clear: () => keep(undefined),
  };
  const keyring = createKeyring({ store, now: () => at });
  const pending = await keyring.create();
  const phrase = pending.phrase("es");
  pending.confirm(phrase);
  const { account } = await pending.finish({ label: "prueba", passkey: false });
  const grant = (await store.load())?.grant ?? "";
  return { keyring, phrase, account, grant, entry: testListing(phrase, 2, at) };
}

/** Los comprobantes de unas personas, como los manda la pasarela. */
export const proofsOf = (...people: Pick<Person, "grant" | "entry">[]) => ({
  grants: people.map(({ grant }) => grant),
  entries: people.map(({ entry }) => entry),
});
