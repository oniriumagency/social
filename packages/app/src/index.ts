/**
 * @social/app: lo que comparten la web y el escritorio. De momento, el cliente de la
 * pasarela y la caché de lo consultado.
 */

export { createGatewayClient } from "./client.ts";
export type { GatewayClient, GatewayOptions, Info, Published } from "./client.ts";
export { GatewayError } from "./errors.ts";
export type { GatewayCode } from "./errors.ts";
export type { SignedEvent } from "./events.ts";
export { createQueryClient, eventQuery, infoQuery } from "./queries.ts";
