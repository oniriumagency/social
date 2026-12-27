import type { Listing, MembershipModule, OpenSecret } from "@social/core/membership";
import { CoreError } from "@social/core";
import { loadMembership } from "@social/core/membership";

import { KeyringError, invalidResponse } from "./errors.ts";
import { deviceGrant } from "./keyring.ts";
import type { StoredKeys } from "./keystore.ts";
import { createListNode, isRejection, withSecret } from "./node.ts";
import type { NodeOptions } from "./node.ts";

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
  | { state: "listed"; status: ListStatus }
  /**
   * La persona se acaba de inscribir y todavía hay poca gente nueva: si diera de alta su
   * cuenta ahora, se podría adivinar que es suya. Vuelve a preparar más tarde. A la hora
   * `until`, en segundos, ya no espera a nadie más.
   */
  | { state: "waiting"; until: number }
  /**
   * Todo descargado. `finish` pide la huella o el PIN: llámalo al pulsar un botón, que
   * algunos navegadores lo exigen.
   */
  | { state: "ready"; finish(options: FinishOptions): Promise<ListStatus> };

export interface ListMembership {
  /** Lo último que se confirmó desde este navegador. `undefined` si no hay nada. */
  status(): Promise<ListStatus | undefined>;
  /** Prepara el alta o la renovación, que son lo mismo. */
  prepare(signal?: AbortSignal): Promise<Preparation>;
}

const DAY = 24 * 60 * 60;
/** Del nivel más alto al más bajo: se pide el mejor que la persona tenga. */
const GROUPS = ["level3", "level2", "level1"] as const;

export function createListMembership(options: NodeOptions): ListMembership {
  const node = createListNode(options);
  const { witnesses, now } = node;

  /** Entrega la entrada guardada y anota la respuesta. Repetirla no crea otra cuenta. */
  async function deliver(
    module: MembershipModule,
    entry: Uint8Array,
    signal?: AbortSignal,
  ): Promise<ListStatus> {
    let answer: Uint8Array;
    try {
      answer = await node.send(entry, signal);
    } catch (err) {
      // La rechazaron: repetirla no sirve. Si fue un corte de red, se guarda para después.
      if (isRejection(err)) await node.update(withoutSending);
      throw err;
    }
    let listing: Listing;
    try {
      listing = module.checkConfirmed(witnesses, entry, answer);
    } catch (err) {
      throw err instanceof CoreError ? invalidResponse(err) : err;
    }
    await node.update((keys) => {
      const listed = { ...withoutSending(keys), listing };
      delete listed.enrolled;
      return listed;
    });
    return toStatus(listing);
  }

  async function finish(
    module: MembershipModule,
    downloaded: readonly Uint8Array[],
    { label, phrase }: FinishOptions,
    signal?: AbortSignal,
  ): Promise<ListStatus> {
    const keys = await node.loaded();
    const at = now();
    const { entry, grant } = await withSecret(module, keys, phrase, (secret) => ({
      entry: bestEntry(secret, downloaded, at, keys.listing?.epoch),
      grant: deviceGrant(secret, keys.device, at, label),
    }));
    // Se guarda antes de enviar: si se corta la conexión, se repite la misma sin pedir otra
    // vez la huella, y sin que la cuenta quede a medias.
    await node.update((keys) => ({ ...keys, ...grant, sending: entry }));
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
      const listing = (await node.store.load())?.listing;
      return listing === undefined ? undefined : toStatus(listing);
    },

    async prepare(signal) {
      const { sending, enrolled, listing } = await node.loaded();
      if (enrolled?.entry !== undefined) throw new KeyringError("E_ENROLL_PENDING");
      const module = await loadMembership();
      if (sending !== undefined) {
        try {
          return { state: "listed", status: await deliver(module, sending, signal) };
        } catch (err) {
          // Ya no vale, por ejemplo porque pasó su hora: se hace otra.
          if (!isRejection(err)) throw err;
        }
      }
      // Se bajan enteros y todos: pedir solo una parte, o un solo nivel, diría quién pregunta.
      const cuts = await node.cuts(module, GROUPS, signal);
      if (enrolled !== undefined && listing === undefined) {
        const { at, before } = enrolled;
        const cut = cuts.get("level2");
        const until = module.accountWait({ witnesses, before, cut, enrolled: at, now: now() });
        if (until !== undefined) return { state: "waiting", until };
      }
      if (cuts.size === 0) throw new KeyringError("E_LIST_EMPTY");
      const downloaded = [...cuts.values()];
      return { state: "ready", finish: (how) => finish(module, downloaded, how, signal) };
    },
  };
}

function withoutSending(keys: StoredKeys): StoredKeys {
  const rest = { ...keys };
  delete rest.sending;
  return rest;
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
