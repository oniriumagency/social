import type { GatewayClient } from "./client.ts";
import { KeyringError } from "./errors.ts";
import type { Keyring } from "./keyring.ts";

export interface Granter {
  /** Se asegura de que la pasarela tiene el permiso de este navegador. Devuelve la cuenta. */
  grant(): Promise<string>;
  /** La pasarela rechazó algo: la próxima vez se envía de nuevo. */
  forget(): void;
}

/** Publica el permiso de este navegador antes de lo primero que firme. */
export function createGranter(
  gateway: Pick<GatewayClient, "publish">,
  keyring: Pick<Keyring, "status">,
): Granter {
  /** El permiso que ya tiene la pasarela. */
  let granted: { grant: string; sent: Promise<unknown> } | undefined;
  return {
    async grant() {
      const keys = await keyring.status();
      if (keys === undefined) throw new KeyringError("E_KEYS_MISSING");
      if (keys.grant !== granted?.grant) {
        granted = { grant: keys.grant, sent: gateway.publish(keys.grant) };
      }
      const mine = granted;
      try {
        await mine.sent;
      } catch (err) {
        if (granted === mine) granted = undefined;
        throw err;
      }
      return keys.account;
    },
    forget() {
      granted = undefined;
    },
  };
}
