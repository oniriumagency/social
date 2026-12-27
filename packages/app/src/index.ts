/**
 * @social/app: lo que comparten la web y el escritorio. De momento, el cliente de la
 * pasarela, la caché de lo consultado, las llaves de este navegador y el alta en la lista.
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
export { createListMembership } from "./list.ts";
export type {
  FinishOptions,
  ListMembership,
  ListOptions,
  ListStatus,
  Preparation,
} from "./list.ts";
export { createQueryClient, eventQuery, infoQuery } from "./queries.ts";
