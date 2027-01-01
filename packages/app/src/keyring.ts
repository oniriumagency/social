import {
  AccountSecret,
  createDeviceKey,
  createPasskey,
  devicePublicKey,
  initCore,
  signWithDevice,
  unlockPasskey,
} from "@social/core";
import type { Draft, PhraseLanguage } from "@social/core";

import { KeyringError } from "./errors.ts";
import { browserKeyStore } from "./keystore.ts";
import type { KeyStore, StoredKeys } from "./keystore.ts";
import type { ModActionKind, ReportReason } from "./mod-actions.ts";

/** Lo que la interfaz puede saber de las llaves. Todo es público. */
export interface KeyringStatus {
  account: string;
  device: string;
  /** `device.grant` vigente. Publicarlo de nuevo no hace daño. */
  grant: string;
  /** Cuándo deja de poder firmar este navegador, en segundos. */
  grantExpiresAt: number;
  /** Cómo se abre la llave principal. */
  unlock: "passkey" | "phrase";
}

export interface SetupOptions {
  /** Nombre de este dispositivo. Es público: que no diga nada de la persona. */
  label: string;
  /**
   * Guardar aquí una copia cifrada que se abre con huella, rostro o PIN. Sin ella, cada
   * renovación pide las 24 palabras.
   */
  passkey: boolean;
}

/** Una cuenta que todavía no está guardada en este navegador. */
export interface PendingAccount {
  readonly account: string;
  /** Las 24 palabras, para enseñarlas. No las guardes en el estado de la interfaz. */
  phrase(language: PhraseLanguage): string;
  /** La persona escribe su frase. Hasta que sea la correcta no se puede terminar. */
  confirm(phrase: string): boolean;
  /**
   * Crea la llave de este navegador y la guarda. Si falla se puede repetir, por ejemplo sin
   * passkey. Después, la frase deja de estar en memoria.
   */
  finish(options: SetupOptions): Promise<KeyringStatus>;
  /** La persona se arrepintió. */
  discard(): void;
}

export interface Keyring {
  status(): Promise<KeyringStatus | undefined>;
  /** Una cuenta nueva. */
  create(): Promise<PendingAccount>;
  /** Una cuenta que ya existe, con sus 24 palabras. */
  restore(phrase: string): Promise<PendingAccount>;
  /** Firma con la llave de este navegador. No pide nada a la persona. */
  sign(draft: Omit<Draft, "account">): Promise<string>;
  /**
   * Permiso nuevo (`device.grant`) para este navegador. Pide huella o PIN, o la frase si no
   * hay copia. La cuenta en la lista se renueva con `createListMembership`.
   */
  renew(label: string, phrase?: string): Promise<KeyringStatus>;
  /**
   * Quita el permiso a otro dispositivo: devuelve el `device.revoke` firmado. Pide huella o PIN,
   * o la frase, como `renew`.
   */
  revoke(device: string, at: number, phrase?: string): Promise<string>;
  /**
   * Firma una decisión de moderación (`mod.action`). Solo vale si esta cuenta es de quien modera.
   * Pide huella o PIN, o la frase, como `renew`.
   */
  moderate(
    draft: { target: string; action: ModActionKind; reason: ReportReason; at: number },
    phrase?: string,
  ): Promise<string>;
  /**
   * Firma el permiso para descartar los reportes sobre algo. Vale un minuto. Pide huella o PIN, o
   * la frase, como `renew`.
   */
  dismissReports(target: string, at: number, phrase?: string): Promise<string>;
  /** Borra las llaves de este navegador. Sin la frase no hay vuelta atrás. */
  forget(): Promise<void>;
}

/** El máximo del protocolo (`docs/06` §4). */
const GRANT_SECONDS = 90 * 24 * 60 * 60;

export interface KeyringOptions {
  store?: KeyStore;
  /** Hora actual, en segundos. */
  now?: () => number;
}

export function createKeyring(options: KeyringOptions = {}): Keyring {
  const store = options.store ?? browserKeyStore();
  const now = options.now ?? (() => Math.floor(Date.now() / 1000));

  async function loaded(): Promise<StoredKeys> {
    const keys = await store.load();
    if (keys === undefined) throw new KeyringError("E_KEYS_MISSING");
    return keys;
  }

  async function begin(make: () => AccountSecret, confirmed: boolean): Promise<PendingAccount> {
    await initCore();
    if ((await store.load()) !== undefined) throw new KeyringError("E_KEYS_EXIST");
    return pending(make(), confirmed);
  }

  function pending(secret: AccountSecret, alreadyConfirmed: boolean): PendingAccount {
    const account = secret.account();
    let confirmed = alreadyConfirmed;
    return {
      account,
      phrase: (language) => secret.phrase(language),
      confirm(phrase) {
        confirmed ||= secret.matchesPhrase(phrase);
        return confirmed;
      },
      async finish({ label, passkey }) {
        if (!confirmed) throw new KeyringError("E_KEYS_PHRASE_UNCONFIRMED");
        const key = await createDeviceKey();
        const device = await devicePublicKey(key);
        const permission = deviceGrant(secret, device, now(), label);
        const sealed = passkey ? await seal(secret) : undefined;
        const keys = { account, device, key, ...permission, sealed };
        // Falla si otra pestaña guardó una cuenta mientras tanto.
        await store.add(keys);
        secret.free();
        return toStatus(keys);
      },
      discard() {
        secret.free();
      },
    };
  }

  return {
    async status() {
      const keys = await store.load();
      return keys === undefined ? undefined : toStatus(keys);
    },

    create: () => begin(() => AccountSecret.generate(), false),
    restore: (phrase) => begin(() => AccountSecret.fromPhrase(phrase), true),

    async sign(draft) {
      await initCore();
      const { account, key } = await loaded();
      return signWithDevice(key, { ...draft, account });
    },

    async renew(label, phrase) {
      const keys = await loaded();
      const renewed = await withRoot(keys, phrase, (secret) => ({
        ...keys,
        ...deviceGrant(secret, keys.device, now(), label),
      }));
      await store.save(renewed);
      return toStatus(renewed);
    },

    async revoke(device, at, phrase) {
      return withRoot(await loaded(), phrase, (secret) => secret.revokeDevice(device, at));
    },

    async moderate({ target, action, reason, at }, phrase) {
      return withRoot(await loaded(), phrase, (secret) =>
        secret.moderate(target, action, reason, at),
      );
    },

    async dismissReports(target, at, phrase) {
      return withRoot(await loaded(), phrase, (secret) => secret.dismissReports(target, at));
    },

    forget: () => store.clear(),
  };
}

/** Abre la llave principal solo mientras dura `use`. */
async function withRoot<T>(
  keys: StoredKeys,
  phrase: string | undefined,
  use: (secret: AccountSecret) => T,
): Promise<T> {
  await initCore();
  const secret = phrase === undefined ? await unseal(keys) : AccountSecret.fromPhrase(phrase);
  try {
    if (secret.account() !== keys.account) throw new KeyringError("E_KEYS_OTHER_ACCOUNT");
    return use(secret);
  } finally {
    secret.free();
  }
}

/** Permiso para que este dispositivo firme por la cuenta, por el plazo máximo. */
export function deviceGrant(
  secret: Pick<AccountSecret, "grantDevice">,
  device: string,
  createdAt: number,
  label: string,
): Pick<StoredKeys, "grant" | "grantExpiresAt"> {
  const grantExpiresAt = createdAt + GRANT_SECONDS;
  return {
    grant: secret.grantDevice(device, createdAt, grantExpiresAt, label),
    grantExpiresAt,
  };
}

/** Crea la passkey y la prueba ya: algunas dicen que sirven y luego no abren nada. */
async function seal(secret: AccountSecret): Promise<StoredKeys["sealed"]> {
  const credentialId = await createPasskey();
  const lock = await unlockPasskey(credentialId);
  try {
    return { credentialId, copy: secret.seal(lock) };
  } finally {
    lock.free();
  }
}

async function unseal({ sealed, account }: StoredKeys): Promise<AccountSecret> {
  if (sealed === undefined) throw new KeyringError("E_KEYS_PHRASE_NEEDED");
  const lock = await unlockPasskey(sealed.credentialId);
  try {
    return AccountSecret.open(lock, sealed.copy, account);
  } finally {
    lock.free();
  }
}

function toStatus(keys: StoredKeys): KeyringStatus {
  return {
    account: keys.account,
    device: keys.device,
    grant: keys.grant,
    grantExpiresAt: keys.grantExpiresAt,
    unlock: keys.sealed === undefined ? "phrase" : "passkey",
  };
}
