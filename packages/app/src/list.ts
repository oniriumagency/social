import type { Listing, MembershipModule, OpenSecret } from "@social/core/membership";
import { CoreError } from "@social/core";
import { loadMembership } from "@social/core/membership";

import { GatewayError, KeyringError, invalidResponse } from "./errors.ts";
import { createHttp } from "./http.ts";
import { deviceGrant } from "./keyring.ts";
import { browserKeyStore } from "./keystore.ts";
import type { KeyStore, StoredKeys } from "./keystore.ts";

/** Dónde está la cuenta en la lista pública. Horas en segundos. */
export interface ListStatus {
  level: 1 | 2 | 3;
  /** Hora desde la que se puede publicar. Como mucho, 12 horas después de pedirlo. */
  validFrom: number;
  /** Después de esta hora no se puede publicar hasta renovar. */
  validUntil: number;
  /** Hasta cuándo vale el nivel 2 o 3. */
  levelUntil: number | undefined;
  /** Desde esta hora conviene renovar al abrir la app. */
  renewAt: number;
}

export interface FinishOptions {
  /** Nombre público de este dispositivo: de paso se renueva su permiso. */
  label: string;
  /** Las 24 palabras, si este navegador no tiene una copia que se abra con huella o PIN. */
  phrase?: string;
}

/** Lo que falta para terminar. */
export type Preparation =
  /** Quedaba un envío a medias y ya está confirmado: no hay que pedir nada. */
  | { done: true; status: ListStatus }
  /**
   * Todo descargado. `finish` pide la huella o el PIN: llámalo al pulsar un botón, que
   * algunos navegadores lo exigen.
   */
  | { done: false; finish(options: FinishOptions): Promise<ListStatus> };

export interface ListMembership {
  /** Lo último que se confirmó desde este navegador. `undefined` si no hay nada. */
  status(): Promise<ListStatus | undefined>;
  /** Prepara el alta o la renovación, que son lo mismo. */
  prepare(signal?: AbortSignal): Promise<Preparation>;
}

export interface ListOptions {
  /** Entrada del nodo (`docs/06` §11.10). */
  baseUrl: string;
  /** Llaves públicas de los testigos. Van en la app: preguntárselas al nodo no protege. */
  witnesses: readonly string[];
  store?: KeyStore;
  /** Hora actual, en segundos. */
  now?: () => number;
  timeoutMs?: number;
}

const DAY = 24 * 60 * 60;
/** Un corte grande por una conexión lenta. */
const DEFAULT_TIMEOUT_MS = 120_000;
/** El máximo de un corte (`docs/06` §11.1). */
const MAX_RESPONSE_BYTES = 8 * 1024 * 1024;
/** Del nivel más alto al más bajo: se pide el mejor que la persona tenga. */
const GROUPS = ["level3", "level2", "level1"] as const;

export function createListMembership(options: ListOptions): ListMembership {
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

  /**
   * Los cortes que haya. Se bajan enteros: pedir solo una parte diría quién pregunta. Todos
   * tienen que ser recientes y no anteriores a los ya vistos, antes de usar ninguno.
   */
  async function cuts(module: MembershipModule, signal?: AbortSignal): Promise<Uint8Array[]> {
    const found: Uint8Array[] = [];
    const seen = { ...(await loaded()).cuts };
    for (const group of GROUPS) {
      try {
        const { bytes } = await http.call(`/v1/list/cuts/${group}`, {}, signal);
        seen[group] = module.checkCut(witnesses, bytes, group, now(), seen[group]);
        found.push(bytes);
      } catch (err) {
        // Un grupo que ya tuvo cortes no deja de tenerlos.
        const missing = err instanceof GatewayError && err.code === "E_NOT_FOUND";
        if (!missing || seen[group] !== undefined) throw err;
      }
    }
    if (found.length === 0) throw new KeyringError("E_LIST_EMPTY");
    await store.save({ ...(await loaded()), cuts: seen });
    return found;
  }

  /** Entrega la entrada guardada y anota la respuesta. Repetirla no crea otra cuenta. */
  async function deliver(
    module: MembershipModule,
    entry: Uint8Array,
    signal?: AbortSignal,
  ): Promise<ListStatus> {
    const headers = { "content-type": "application/json" };
    const body = new Uint8Array(entry);
    let answer: Uint8Array;
    try {
      const init = { method: "POST", headers, body };
      answer = (await http.call("/v1/list/entries", init, signal)).bytes;
    } catch (err) {
      // La rechazaron: repetirla no sirve. Si fue un corte de red, se guarda para después.
      if (isRejection(err)) await saveWithoutSending({});
      throw err;
    }
    let listing: Listing;
    try {
      listing = module.checkConfirmed(witnesses, entry, answer);
    } catch (err) {
      throw err instanceof CoreError ? invalidResponse(err) : err;
    }
    await saveWithoutSending({ listing });
    return toStatus(listing);
  }

  async function saveWithoutSending(changes: Partial<StoredKeys>): Promise<void> {
    const keys = { ...(await loaded()), ...changes };
    delete keys.sending;
    await store.save(keys);
  }

  async function finish(
    module: MembershipModule,
    downloaded: readonly Uint8Array[],
    { label, phrase }: FinishOptions,
    signal?: AbortSignal,
  ): Promise<ListStatus> {
    const keys = await loaded();
    const secret = await module.unlock(howToUnlock(keys, phrase));
    let entry: Uint8Array;
    let grant: Pick<StoredKeys, "grant" | "grantExpiresAt">;
    try {
      if (secret.account() !== keys.account) throw new KeyringError("E_KEYS_OTHER_ACCOUNT");
      const at = now();
      entry = bestEntry(secret, downloaded, at, keys.listing?.epoch);
      grant = deviceGrant(secret, keys.device, at, label);
    } finally {
      secret.free();
    }
    // Se guarda antes de enviar: si se corta la conexión, se repite la misma sin pedir otra
    // vez la huella, y sin que la cuenta quede a medias.
    await store.save({ ...keys, ...grant, sending: entry });
    return deliver(module, entry, signal);
  }

  /** La entrada del nivel más alto en el que está la persona. */
  function bestEntry(
    secret: OpenSecret,
    downloaded: readonly Uint8Array[],
    at: number,
    lastEpoch: number | undefined,
  ): Uint8Array {
    let reason: unknown;
    for (const cut of downloaded) {
      try {
        return secret.accountEntry({ witnesses, cut, now: at, lastEpoch });
      } catch (err) {
        const code = err instanceof CoreError ? err.code : undefined;
        if (code === "E_CUT_TOO_SMALL") reason = err;
        else if (code === "E_CRYPTO_NOT_A_MEMBER") reason ??= err;
        else throw err;
      }
    }
    throw reason;
  }

  return {
    async status() {
      const listing = (await store.load())?.listing;
      return listing === undefined ? undefined : toStatus(listing);
    },

    async prepare(signal) {
      const { sending } = await loaded();
      const module = await loadMembership();
      if (sending !== undefined) {
        try {
          return { done: true, status: await deliver(module, sending, signal) };
        } catch (err) {
          // Ya no vale, por ejemplo porque pasó su hora: se hace otra.
          if (!isRejection(err)) throw err;
        }
      }
      const downloaded = await cuts(module, signal);
      return { done: false, finish: (how) => finish(module, downloaded, how, signal) };
    },
  };
}

/** La lista rechazó la entrada: ni un corte de red ni una respuesta que no se entiende. */
function isRejection(err: unknown): boolean {
  return err instanceof GatewayError && !err.retryable && err.code !== "E_RESPONSE_INVALID";
}

function howToUnlock({ sealed, account }: StoredKeys, phrase: string | undefined) {
  if (phrase !== undefined) return { phrase };
  if (sealed === undefined) throw new KeyringError("E_KEYS_PHRASE_NEEDED");
  return { ...sealed, account };
}

function toStatus(listing: Listing): ListStatus {
  return {
    level: listing.level,
    validFrom: listing.valid_from,
    validUntil: listing.valid_until,
    levelUntil: listing.level_until,
    // `docs/05` §8.
    renewAt: listing.valid_from + (listing.level === 1 ? 10 : 5) * DAY,
  };
}
