/**
 * Invitaciones, alta y renovación en la lista pública (ADR-043 y ADR-047). Es otro módulo
 * WASM, de unos 2 MB, con el núcleo entero y el sistema de pruebas: se descarga solo cuando
 * hace falta. El secreto se abre aquí mismo y no pasa por JavaScript de un módulo a otro.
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

export interface OfferRequest {
  witnesses: readonly string[];
  /** Último corte de quienes invitan, en los bytes exactos que llegaron. */
  cut: Uint8Array;
  now: number;
  /** De 0 a 9, sin repetir en el mismo periodo de 30 días. */
  slot: number;
  /** Decir al invitado cuál es la cuenta de quien invita. */
  share: boolean;
}

/** Una invitación recién hecha. */
export interface InviteOffer {
  /** Lo que se da al invitado. Es un secreto: quien lo tenga puede usarlo. */
  code: string;
  /** Lo que guarda el nodo. */
  parcel: Uint8Array;
  /** Hasta cuándo se puede usar, en segundos. */
  expiresAt: number;
}

/** Lo que se ve de una invitación al abrirla. */
export interface InviteInfo {
  expires_at: number;
  /** Cuenta que dice ser la de quien invita. No está comprobado. */
  from?: string;
}

export interface WaitRequest {
  witnesses: readonly string[];
  /** Corte del nivel 2 que había al inscribirse, si había. */
  before: Uint8Array | undefined;
  /** El último corte del nivel 2, si hay. */
  cut: Uint8Array | undefined;
  /** Hora a la que la persona se inscribió. */
  enrolled: number;
  now: number;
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
  /** Invita con una casilla libre. Hace una prueba, así que también tarda. */
  offerInvite(request: OfferRequest): InviteOffer;
  /** Entrada que inscribe a la persona. Falla con `E_ENTRY_WINDOW` si la invitación venció. */
  enrollEntry(inviteRootKey: string, code: string, parcel: Uint8Array, now: number): Uint8Array;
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
  /** Periodo de 30 días en que cae `now` y cuántas casillas tiene, desde la 0. */
  inviteSlots(now: number): { period: number; count: number };
  /** Nombre del paquete de un código en el nodo. Falla con `E_INVITE_CODE` si está mal copiado. */
  inviteBox(code: string): string;
  /** Falla con `E_CRYPTO_AEAD` si el paquete no es el de ese código o está dañado. */
  openInvite(code: string, parcel: Uint8Array): InviteInfo;
  /** Comprueba que `answer` es la inscripción `sent`, confirmada por los testigos. */
  checkEnrolled(
    witnesses: readonly string[],
    inviteRootKey: string,
    sent: Uint8Array,
    answer: Uint8Array,
  ): void;
  /**
   * Hasta cuándo espera, como mucho, quien se acaba de inscribir antes de dar de alta su
   * cuenta. `undefined` si ya puede.
   */
  accountWait(request: WaitRequest): number | undefined;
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
    inviteSlots: (now) => ({
      period: call(() => wasm.invitePeriod(now)),
      count: wasm.inviteSlots(),
    }),
    inviteBox: (code) => call(() => wasm.inviteBox(code)),
    openInvite: (code, parcel) =>
      JSON.parse(call(() => wasm.openInvite(code, parcel))) as InviteInfo,
    checkEnrolled: (witnesses, inviteRootKey, sent, answer) => {
      call(() => {
        wasm.checkConfirmedEnrollment([...witnesses], inviteRootKey, sent, answer);
      });
    },
    accountWait: ({ witnesses, before, cut, enrolled, now }) =>
      call(() => wasm.accountWait([...witnesses], before, cut, enrolled, now)),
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
    offerInvite: ({ witnesses, cut, now, slot, share }) => {
      const offer = call(() => secret.offerInvite([...witnesses], cut, now, slot, share));
      try {
        return { code: offer.code as string, parcel: offer.parcel, expiresAt: offer.expiresAt };
      } finally {
        offer.free();
      }
    },
    enrollEntry: (inviteRootKey, code, parcel, now) =>
      call(() => secret.enrollEntry(inviteRootKey, code, parcel, now)),
    free: () => {
      secret.free();
    },
  };
}
