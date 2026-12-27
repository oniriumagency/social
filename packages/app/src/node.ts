import type { MembershipModule, OpenSecret } from "@social/core/membership";

import { GatewayError, KeyringError } from "./errors.ts";
import { createHttp } from "./http.ts";
import type { Http } from "./http.ts";
import { browserKeyStore } from "./keystore.ts";
import type { KeyStore, StoredKeys } from "./keystore.ts";

export interface NodeOptions {
  /** Entrada del nodo (`docs/06` §11.10). */
  baseUrl: string;
  /** Llaves públicas de los testigos. Van en la app: preguntárselas al nodo no protege. */
  witnesses: readonly string[];
  store?: KeyStore;
  /** Hora actual, en segundos. */
  now?: () => number;
  timeoutMs?: number;
}

/** Lo que comparten el alta y las invitaciones: el nodo, del que no se fían, y las llaves. */
export interface ListNode {
  readonly witnesses: readonly string[];
  readonly http: Http;
  readonly store: KeyStore;
  now(): number;
  loaded(): Promise<StoredKeys>;
  /** Cambia lo guardado sin pisar lo demás. */
  update(change: (keys: StoredKeys) => StoredKeys): Promise<void>;
  /**
   * El último corte de cada grupo que tenga uno. Todos tienen que ser recientes y no
   * anteriores a los ya vistos, antes de usar ninguno.
   */
  cuts(
    module: MembershipModule,
    groups: readonly string[],
    signal?: AbortSignal,
  ): Promise<Map<string, Uint8Array>>;
  /** Entrega una entrada y devuelve lo que contesta el nodo, sin comprobar. */
  send(entry: Uint8Array, signal?: AbortSignal): Promise<Uint8Array>;
}

/** Un corte grande por una conexión lenta. */
const DEFAULT_TIMEOUT_MS = 120_000;
/** El máximo de un corte (`docs/06` §11.1). */
const MAX_RESPONSE_BYTES = 8 * 1024 * 1024;

export function createListNode(options: NodeOptions): ListNode {
  const { witnesses } = options;
  const store = options.store ?? browserKeyStore();
  const now = options.now ?? (() => Math.floor(Date.now() / 1000));
  const http = createHttp({
    baseUrl: options.baseUrl,
    timeoutMs: options.timeoutMs ?? DEFAULT_TIMEOUT_MS,
    maxResponseBytes: MAX_RESPONSE_BYTES,
  });

  async function loaded(): Promise<StoredKeys> {
    const keys = await store.load();
    if (keys === undefined) throw new KeyringError("E_KEYS_MISSING");
    return keys;
  }

  async function update(change: (keys: StoredKeys) => StoredKeys): Promise<void> {
    await store.save(change(await loaded()));
  }

  return {
    witnesses,
    http,
    store,
    now,
    loaded,
    update,

    async cuts(module, groups, signal) {
      const found = new Map<string, Uint8Array>();
      const seen = { ...(await loaded()).cuts };
      for (const group of groups) {
        try {
          const { bytes } = await http.call(`/v1/list/cuts/${group}`, {}, signal);
          seen[group] = module.checkCut(witnesses, bytes, group, now(), seen[group]);
          found.set(group, bytes);
        } catch (err) {
          // Un grupo que ya tuvo cortes no deja de tenerlos.
          const missing = err instanceof GatewayError && err.code === "E_NOT_FOUND";
          if (!missing || seen[group] !== undefined) throw err;
        }
      }
      await update((keys) => ({ ...keys, cuts: seen }));
      return found;
    },

    async send(entry, signal) {
      const headers = { "content-type": "application/json" };
      const init = { method: "POST", headers, body: new Uint8Array(entry) };
      return (await http.call("/v1/list/entries", init, signal)).bytes;
    },
  };
}

/** El nodo rechazó lo enviado: ni un corte de red ni una respuesta que no se entiende. */
export function isRejection(err: unknown): boolean {
  return err instanceof GatewayError && !err.retryable && err.code !== "E_RESPONSE_INVALID";
}

/**
 * Abre el secreto de la cuenta, lo usa y lo borra. Pide la huella o el PIN: algunos
 * navegadores exigen que sea justo después de pulsar un botón.
 */
export async function withSecret<T>(
  module: MembershipModule,
  { account, sealed }: StoredKeys,
  phrase: string | undefined,
  use: (secret: OpenSecret) => T,
): Promise<T> {
  const secret = await module.unlock(howToUnlock(account, sealed, phrase));
  try {
    if (secret.account() !== account) throw new KeyringError("E_KEYS_OTHER_ACCOUNT");
    return use(secret);
  } finally {
    secret.free();
  }
}

function howToUnlock(account: string, sealed: StoredKeys["sealed"], phrase: string | undefined) {
  if (phrase !== undefined) return { phrase };
  if (sealed === undefined) throw new KeyringError("E_KEYS_PHRASE_NEEDED");
  return { ...sealed, account };
}
