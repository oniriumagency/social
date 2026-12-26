import { eventId, initCore, verifyEnvelope } from "@social/core";

import { GatewayError, invalidResponse } from "./errors.ts";
import { receiveEvent } from "./events.ts";
import type { SignedEvent } from "./events.ts";
import type { components, paths } from "./generated/gateway.ts";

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
const LOCAL_HOSTS = ["localhost", "127.0.0.1", "[::1]"];

interface Answer {
  status: number;
  bytes: Uint8Array;
}

export function createGatewayClient(options: GatewayOptions): GatewayClient {
  const base = new URL(options.baseUrl);
  if (
    base.protocol !== "https:" &&
    !(base.protocol === "http:" && LOCAL_HOSTS.includes(base.hostname))
  ) {
    throw new TypeError("la pasarela exige https");
  }
  const baseUrl = base.origin;
  const timeoutMs = options.timeoutMs ?? DEFAULT_TIMEOUT_MS;

  async function call(path: string, init: RequestInit, signal?: AbortSignal): Promise<Answer> {
    const timeout = AbortSignal.timeout(timeoutMs);
    try {
      const response = await fetch(baseUrl + path, {
        ...init,
        // Ni cookies ni página de origen: la API no usa sesiones.
        credentials: "omit",
        referrerPolicy: "no-referrer",
        redirect: "error",
        signal: signal === undefined ? timeout : AbortSignal.any([signal, timeout]),
      });
      const bytes = await readLimited(response);
      if (!response.ok) throw serverError(response.status, bytes);
      return { status: response.status, bytes };
    } catch (err) {
      // Si canceló quien llama, no es un fallo de la pasarela.
      signal?.throwIfAborted();
      if (err instanceof GatewayError) throw err;
      throw new GatewayError(timeout.aborted ? "E_TIMEOUT" : "E_NETWORK", true, err);
    }
  }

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

async function readLimited(response: Response): Promise<Uint8Array> {
  const chunks: Uint8Array[] = [];
  let size = 0;
  // Con un lector y no con `for await`, que no está en todos los navegadores.
  const reader = response.body?.getReader();
  for (;;) {
    const part = await reader?.read();
    if (part?.value === undefined) break;
    size += part.value.length;
    if (size > MAX_RESPONSE_BYTES) {
      await reader?.cancel();
      throw invalidResponse();
    }
    chunks.push(part.value);
  }
  const bytes = new Uint8Array(size);
  let at = 0;
  for (const chunk of chunks) {
    bytes.set(chunk, at);
    at += chunk.length;
  }
  return bytes;
}

function serverError(status: number, bytes: Uint8Array): GatewayError {
  const retryable = status === 429 || status >= 500;
  let body: unknown;
  try {
    body = parseJson(bytes);
  } catch {
    // Contestó otro, por ejemplo un proxy.
  }
  const error = isRecord(body) ? body["error"] : undefined;
  const code = isRecord(error) ? error["code"] : undefined;
  return typeof code === "string" && /^E_[A-Z0-9_]{1,62}$/.test(code)
    ? new GatewayError(code, retryable)
    : new GatewayError("E_RESPONSE_INVALID", retryable);
}

function parseJson(bytes: Uint8Array): unknown {
  try {
    return JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(bytes)) as unknown;
  } catch (err) {
    throw invalidResponse(err);
  }
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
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
