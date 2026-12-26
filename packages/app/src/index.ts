/**
 * @social/app: lo que comparten la web y el escritorio. De momento, el cliente de la
 * pasarela, la caché de lo consultado y las llaves de este navegador.
 */

export { createGatewayClient } from "./client.ts";
export type { GatewayClient, GatewayOptions, Info, Published } from "./client.ts";
export { GatewayError, KeyringError } from "./errors.ts";
export type { GatewayCode, KeyringCode } from "./errors.ts";
export type { SignedEvent } from "./events.ts";
export { createKeyring } from "./keyring.ts";
export type {
  Keyring,
  KeyringOptions,
  KeyringStatus,
  PendingAccount,
  SetupOptions,
} from "./keyring.ts";
export type { KeyStore, StoredKeys } from "./keystore.ts";
export { createQueryClient, eventQuery, infoQuery } from "./queries.ts";
