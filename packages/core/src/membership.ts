/**
 * Alta y renovación en la lista pública (ADR-043). Es otro módulo WASM, de unos 2 MB, con el
 * núcleo entero y el sistema de pruebas: se descarga solo al dar de alta o renovar. El
 * secreto se abre aquí mismo y no pasa por JavaScript de un módulo a otro.
 */

import { call, callAsync } from "./error.ts";
import type { AccountSecret } from "./generated/social_membership.js";
import type { CoreSource } from "./index.ts";

type Wasm = typeof import("./generated/social_membership.js");

/** Con qué se abre el secreto de la cuenta: la copia de este navegador o las 24 palabras. */
export type Unlock =
  { credentialId: Uint8Array; copy: Uint8Array; account: string } | { phrase: string };

/** Una cuenta confirmada en la lista. Horas en segundos. */
export interface Listing {
  level: 1 | 2 | 3;
  epoch: number;
  valid_from: number;
  valid_until: number;
  /** Hasta cuándo vale el nivel 2 o 3. Después cuenta como nivel 1. */
  level_until?: number;
}

export interface EntryRequest {
  /** Llaves públicas de los testigos que trae la app. */
  witnesses: readonly string[];
  /** Corte, en los bytes exactos que llegaron. */
  cut: Uint8Array;
  /** Hora actual, en segundos. */
  now: number;
  /** Época de la última entrada confirmada de esta cuenta, si se conoce. */
  lastEpoch: number | undefined;
}

/** El secreto abierto. Quien lo pide llama a `free()` en cuanto termina, que lo borra. */
export interface OpenSecret {
  account(): string;
  grantDevice(device: string, createdAt: number, expiresAt: number, label: string): string;
  /**
   * Hace la prueba y firma la entrada. Tarda entre medio segundo y unos pocos, y mientras
   * tanto la página no responde. Falla con `E_CRYPTO_NOT_A_MEMBER` si la persona no está en
   * ese corte.
   */
  accountEntry(request: EntryRequest): Uint8Array;
  free(): void;
}

export interface MembershipModule {
  /** Con la copia de este navegador, pide la huella, el rostro o el PIN. */
  unlock(how: Unlock): Promise<OpenSecret>;
  /**
   * Comprueba el corte que ofrece un nodo como el último de `group` y devuelve su número.
   * `seen` es el más alto que se ha visto de ese grupo. Falla con `E_CUT_STALE` si es viejo.
   */
  checkCut(
    witnesses: readonly string[],
    cut: Uint8Array,
    group: string,
    now: number,
    seen: number | undefined,
  ): number;
  /** Comprueba que `answer` es la entrada `sent`, confirmada por los testigos. */
  checkConfirmed(witnesses: readonly string[], sent: Uint8Array, answer: Uint8Array): Listing;
  /** Ejecuta un archivo de vectores dorados con este módulo. */
  runVectorSuite(text: string): { passed: number; failures: string[] };
}

let loading: Promise<MembershipModule> | undefined;

/** Descarga el módulo la primera vez. Si falla, la siguiente llamada lo vuelve a intentar. */
export function loadMembership(source?: CoreSource): Promise<MembershipModule> {
  loading ??= load(source).catch((err: unknown) => {
    loading = undefined;
    throw err;
  });
  return loading;
}

async function load(source?: CoreSource): Promise<MembershipModule> {
  const wasm = await import("./generated/social_membership.js");
  await wasm.default(source === undefined ? undefined : { module_or_path: source });
  return {
    unlock: async (how) => open(await unlock(wasm, how)),
    checkCut: (witnesses, cut, group, now, seen) =>
      call(() => wasm.checkOfferedCut([...witnesses], cut, group, now, seen)),
    checkConfirmed: (witnesses, sent, answer) =>
      JSON.parse(call(() => wasm.checkConfirmedAccount([...witnesses], sent, answer))) as Listing,
    runVectorSuite: (text) =>
      JSON.parse(wasm.runVectorSuite(text)) as { passed: number; failures: string[] },
  };
}

async function unlock(wasm: Wasm, how: Unlock): Promise<AccountSecret> {
  if ("phrase" in how) return call(() => wasm.AccountSecret.fromPhrase(how.phrase));
  const lock = await callAsync(() => wasm.unlockPasskey(how.credentialId));
  try {
    return call(() => wasm.AccountSecret.open(lock, how.copy, how.account));
  } finally {
    lock.free();
  }
}

function open(secret: AccountSecret): OpenSecret {
  return {
    account: () => call(() => secret.account()),
    grantDevice: (device, createdAt, expiresAt, label) =>
      call(() => secret.grantDevice(device, createdAt, expiresAt, label)),
    accountEntry: ({ witnesses, cut, now, lastEpoch }) =>
      call(() => secret.accountEntry([...witnesses], cut, now, lastEpoch)),
    free: () => {
      secret.free();
    },
  };
}
