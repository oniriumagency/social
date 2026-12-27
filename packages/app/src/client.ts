import { eventId, initCore, verifyEnvelope } from "@social/core";

import { invalidResponse } from "./errors.ts";
import { receiveEvent } from "./events.ts";
import type { SignedEvent } from "./events.ts";
import type { components, paths } from "./generated/gateway.ts";
import { createHttp, isRecord, parseJson } from "./http.ts";

/** Datos de la pasarela. */
export type Info = components["schemas"]["Info"];

/** Resultado de publicar. */
export interface Published {
  id: string;
  /** Falso si la pasarela ya lo tenía. */
  isNew: boolean;
}

export interface GatewayOptions {
  /** Dirección de la pasarela. Con `https`, salvo en este mismo equipo. */
  baseUrl: string;
  /** Lo que se espera por una respuesta, en milisegundos. */
  timeoutMs?: number;
}

export interface GatewayClient {
  readonly baseUrl: string;
  info(signal?: AbortSignal): Promise<Info>;
  /** Un evento, con la firma ya comprobada. */
  event(id: string, signal?: AbortSignal): Promise<SignedEvent>;
  /** Envía un evento firmado. Repetir el mismo no lo duplica. */
  publish(event: string, signal?: AbortSignal): Promise<Published>;
}

const DEFAULT_TIMEOUT_MS = 15_000;
/** Ninguna respuesta de hoy se acerca. Evita que una pasarela llene la memoria. */
const MAX_RESPONSE_BYTES = 1024 * 1024;

export function createGatewayClient(options: GatewayOptions): GatewayClient {
  const { baseUrl, call } = createHttp({
    baseUrl: options.baseUrl,
    timeoutMs: options.timeoutMs ?? DEFAULT_TIMEOUT_MS,
    maxResponseBytes: MAX_RESPONSE_BYTES,
  });

  return {
    baseUrl,

    async info(signal) {
      const path: keyof paths = "/v1/info";
      const info = parseJson((await call(path, {}, signal)).bytes);
      if (!isInfo(info)) throw invalidResponse();
      return info;
    },

    async event(id, signal) {
      // La pasarela admite mayúsculas, pero devuelve el `id` en minúsculas.
      if (!/^[0-9a-f]{64}$/.test(id)) throw new TypeError("el id no es de un evento");
      const path: keyof paths = "/v1/events/{id}";
      const url = path.replace("{id}", encodeURIComponent(id));
      const event = await receiveEvent((await call(url, {}, signal)).bytes);
      // Un evento auténtico, pero que no es el pedido, también es un engaño.
      if (event.id !== id) throw invalidResponse();
      return event;
    },

    async publish(event, signal) {
      await initCore();
      const body = verifyEnvelope(event);
      const id = eventId(body);
      const path: keyof paths = "/v1/events";
      const headers = { "content-type": "application/json" };
      const answer = await call(path, { method: "POST", headers, body }, signal);
      const accepted = parseJson(answer.bytes);
      if (!isRecord(accepted) || accepted["id"] !== id) throw invalidResponse();
      return { id, isNew: answer.status === 201 };
    },
  };
}

function isInfo(value: unknown): value is Info {
  if (!isRecord(value) || !isRecord(value["limits"])) return false;
  const { protocol_versions: versions, registry_keys: keys, catalog_version: catalog } = value;
  return (
    typeof value["gateway_version"] === "string" &&
    Array.isArray(versions) &&
    versions.every((v) => Number.isSafeInteger(v)) &&
    Array.isArray(keys) &&
    keys.every((k) => typeof k === "string") &&
    Number.isSafeInteger(value["limits"]["max_event_bytes"]) &&
    Number.isSafeInteger(value["limits"]["max_tags"]) &&
    (catalog === undefined || typeof catalog === "string")
  );
}
