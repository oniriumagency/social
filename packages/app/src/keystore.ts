import type { DeviceKeyHandle } from "@social/core";
import type { Listing } from "@social/core/membership";

import { KeyringError } from "./errors.ts";

/** Lo que guarda este navegador. Nada de esto, por sí solo, deja firmar en otro equipo. */
export interface StoredKeys {
  account: string;
  device: string;
  key: DeviceKeyHandle;
  /** Último `device.grant`, por si no llegó a publicarse. */
  grant: string;
  grantExpiresAt: number;
  /** Copia cifrada del secreto de la cuenta. Falta si la persona no usa passkey. */
  sealed: { credentialId: Uint8Array; copy: Uint8Array } | undefined;
  /** Número del último corte visto de cada grupo de la lista. */
  cuts?: Partial<Record<string, number>>;
  /** Última entrada confirmada en la lista. */
  listing?: Listing;
  /** Entrada enviada cuya respuesta no llegó. */
  sending?: Uint8Array;
  /** Inscripción con una invitación. Se borra al dar de alta la cuenta. */
  enrolled?: Enrollment;
  /** Cuenta que dijo ser la de quien invitó. Se borra al contestar si se quiere seguir. */
  invitedBy?: string;
  /** Invitaciones hechas desde este navegador. */
  invites?: SentInvite[];
}

export interface Enrollment {
  /** Hora de la inscripción, en segundos. */
  at: number;
  /** Corte del nivel 2 que había entonces, para contar quién más se inscribe. */
  before: Uint8Array | undefined;
  /** La entrada, mientras no se sepa si llegó. */
  entry?: Uint8Array;
}

export interface SentInvite {
  /** Periodo de 30 días y casilla que gastó. */
  period: number;
  slot: number;
  expiresAt: number;
  /** Se borra al vencer. */
  code?: string;
  /** El paquete, mientras no se sepa si llegó al nodo. */
  pending?: { box: string; parcel: Uint8Array };
}

/** Dónde se guardan las llaves. En la web, IndexedDB; el escritorio traerá el suyo. */
export interface KeyStore {
  load(): Promise<StoredKeys | undefined>;
  /** Guarda una cuenta nueva. Falla con `E_KEYS_EXIST` si ya hay una, y no la toca. */
  add(keys: StoredKeys): Promise<void>;
  /** Sustituye lo guardado. */
  save(keys: StoredKeys): Promise<void>;
  clear(): Promise<void>;
}

const STORE = "keys";
const CURRENT = "current";

/**
 * IndexedDB guarda el asa de la llave sin dejar leerla, y eso `localStorage` no lo sabe. Quien
 * modera usa otra `database`: esa cuenta va aparte de la personal (ADR-060).
 */
export function browserKeyStore(database = "social-keys"): KeyStore {
  const run = <T>(mode: IDBTransactionMode, use: Use<T>) => runIn(database, mode, use);
  return {
    load: () => run("readonly", (store) => store.get(CURRENT) as IDBRequest<StoredKeys>),
    add: async (keys) => {
      await run("readwrite", (store) => store.add(keys, CURRENT));
    },
    save: async (keys) => {
      await run("readwrite", (store) => store.put(keys, CURRENT));
    },
    clear: async () => {
      await run("readwrite", (store) => store.delete(CURRENT));
    },
  };
}

type Use<T> = (store: IDBObjectStore) => IDBRequest<T>;

async function runIn<T>(name: string, mode: IDBTransactionMode, use: Use<T>): Promise<T> {
  let database: IDBDatabase | undefined;
  try {
    const opening = indexedDB.open(name, 1);
    opening.onupgradeneeded = () => {
      opening.result.createObjectStore(STORE);
    };
    database = await settled(opening);
    const transaction = database.transaction(STORE, mode, { durability: "strict" });
    const done = new Promise<void>((resolve, reject) => {
      transaction.oncomplete = () => {
        resolve();
      };
      transaction.onabort = () => {
        reject(transaction.error ?? new Error("cancelada"));
      };
    });
    const [result] = await Promise.all([settled(use(transaction.objectStore(STORE))), done]);
    return result;
  } catch (err) {
    const taken = err instanceof DOMException && err.name === "ConstraintError";
    throw new KeyringError(taken ? "E_KEYS_EXIST" : "E_KEYS_STORAGE", err);
  } finally {
    database?.close();
  }
}

function settled<T>(request: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    request.onsuccess = () => {
      resolve(request.result);
    };
    request.onerror = () => {
      reject(request.error ?? new Error("sin detalle"));
    };
  });
}
