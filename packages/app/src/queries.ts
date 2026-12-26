import { QueryClient } from "@tanstack/query-core";
import type { FetchQueryOptions } from "@tanstack/query-core";

import type { GatewayClient, Info } from "./client.ts";
import { GatewayError } from "./errors.ts";
import type { SignedEvent } from "./events.ts";

const SECOND = 1000;
const MINUTE = 60 * SECOND;

/**
 * Caché de lo consultado. Vive solo en memoria: no deja en el dispositivo un rastro de lo
 * que la persona leyó.
 */
export function createQueryClient(): QueryClient {
  return new QueryClient({
    defaultOptions: {
      queries: {
        staleTime: 30 * SECOND,
        gcTime: 5 * MINUTE,
        retry: (failures, err) => failures < 2 && err instanceof GatewayError && err.retryable,
      },
    },
  });
}

/** Datos de la pasarela. Cambian con cada versión, no de un momento a otro. */
export function infoQuery(gateway: GatewayClient) {
  return {
    queryKey: [gateway.baseUrl, "info"],
    queryFn: ({ signal }) => gateway.info(signal),
    staleTime: 10 * MINUTE,
  } satisfies FetchQueryOptions<Info>;
}

/** Un evento. No cambia nunca, pero se puede borrar: por eso también caduca. */
export function eventQuery(gateway: GatewayClient, id: string) {
  return {
    queryKey: [gateway.baseUrl, "event", id],
    queryFn: ({ signal }) => gateway.event(id, signal),
  } satisfies FetchQueryOptions<SignedEvent>;
}
