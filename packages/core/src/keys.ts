/**
 * Llaves de la cuenta y de este navegador (ADR-040). Aquí no hay criptografía: todo lo hace
 * el núcleo. La llave de `DeviceKeyHandle` no la puede leer nadie. `Lock` y `AccountSecret`
 * viven en la memoria de WASM, que un script inyectado sí podría leer: libéralos enseguida.
 */

import * as wasm from "./generated/social_core.js";
import { call, callAsync } from "./error.ts";

/** Idiomas de la frase de recuperación. */
export type PhraseLanguage = "es" | "en";

declare const deviceKey: unique symbol;

/** Asa de la llave de este navegador. Se puede guardar en IndexedDB, pero no copiar. */
export interface DeviceKeyHandle {
  readonly [deviceKey]: true;
}

/** Lo que abre la copia cifrada, tras poner la huella o el PIN. */
export type Lock = wasm.Lock;

/**
 * Secreto de una cuenta, en la memoria del núcleo. Quien lo pide llama a `free()` en cuanto
 * termina, que lo borra.
 */
export class AccountSecret {
  readonly #inner: wasm.AccountSecret;

  private constructor(inner: wasm.AccountSecret) {
    this.#inner = inner;
  }

  static generate(): AccountSecret {
    return new AccountSecret(call(() => wasm.AccountSecret.generate()));
  }

  /** De las 24 palabras, en cualquiera de los idiomas y aunque falten tildes. */
  static fromPhrase(phrase: string): AccountSecret {
    return new AccountSecret(call(() => wasm.AccountSecret.fromPhrase(phrase)));
  }

  /** Abre la copia cifrada de la cuenta `account`. */
  static open(lock: Lock, sealed: Uint8Array, account: string): AccountSecret {
    return new AccountSecret(call(() => wasm.AccountSecret.open(lock, sealed, account)));
  }

  /** Las 24 palabras. Solo para enseñarlas a su dueño: no las guardes en ningún estado. */
  phrase(language: PhraseLanguage): string {
    return call(() => this.#inner.phrase(language) as string);
  }

  matchesPhrase(phrase: string): boolean {
    return this.#inner.matchesPhrase(phrase);
  }

  /** Identificador público de la cuenta. */
  account(): string {
    return call(() => this.#inner.account());
  }

  /** Permiso firmado para que `device` firme por la cuenta. Horas en segundos. */
  grantDevice(device: string, createdAt: number, expiresAt: number, label: string): string {
    return call(() => this.#inner.grantDevice(device, createdAt, expiresAt, label));
  }

  revokeDevice(device: string, createdAt: number): string {
    return call(() => this.#inner.revokeDevice(device, createdAt));
  }

  /** Acción de moderación. Solo la acepta el servidor si esta cuenta es de un operador. */
  moderate(target: string, action: string, reason: string, createdAt: number): string {
    return call(() => this.#inner.moderate(target, action, reason, createdAt));
  }

  /** Permiso de un minuto para descartar los reportes sobre `target`, igual que `moderate`. */
  dismissReports(target: string, createdAt: number): string {
    return call(() => this.#inner.dismissReports(target, createdAt));
  }

  /** Copia cifrada, para guardar en este navegador. */
  seal(lock: Lock): Uint8Array {
    return call(() => this.#inner.seal(lock));
  }

  free(): void {
    this.#inner.free();
  }
}

/** Crea la llave de este navegador. Falla con `E_CRYPTO_WEB_KEY_UNSUPPORTED` si no sabe. */
export function createDeviceKey(): Promise<DeviceKeyHandle> {
  return callAsync(async () => (await wasm.createDeviceKey()) as DeviceKeyHandle);
}

export function devicePublicKey(key: DeviceKeyHandle): Promise<string> {
  return callAsync(() => wasm.devicePublicKey(key));
}

/** Lo que firma un dispositivo. El núcleo pone la versión, el firmante, el `id` y la firma. */
export interface Draft {
  account: string;
  created_at: number;
  kind: string;
  tags: readonly (readonly [string, string])[];
  content: Readonly<Record<string, unknown>>;
}

/** Firma con la llave de este navegador. Devuelve el evento listo para publicar. */
export function signWithDevice(key: DeviceKeyHandle, draft: Draft): Promise<string> {
  return callAsync(() => wasm.signWithDevice(key, JSON.stringify(draft)));
}

/** Crea una passkey y devuelve su identificador, que no es secreto. */
export function createPasskey(): Promise<Uint8Array> {
  return callAsync(() => wasm.createPasskey());
}

/**
 * Pide la huella, el rostro o el PIN. Falla con `E_CRYPTO_PASSKEY_UNSUPPORTED` si esta
 * passkey no sabe abrir la copia, o con `E_CRYPTO_PASSKEY_DENIED` si la persona no quiso.
 */
export function unlockPasskey(credentialId: Uint8Array): Promise<Lock> {
  return callAsync(() => wasm.unlockPasskey(credentialId));
}
