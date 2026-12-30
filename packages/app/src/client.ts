import { eventId, initCore, verifyEnvelope } from "@social/core";
import { checkImage } from "@social/core/images";

import { invalidResponse } from "./errors.ts";
import { receiveEvent } from "./events.ts";
import type { SignedEvent } from "./events.ts";
import type { components, paths } from "./generated/gateway.ts";
import { createHttp, isRecord, parseJson } from "./http.ts";
import type { PreparedImage } from "./images.ts";
import type { Keyring } from "./keyring.ts";

/** Datos de la pasarela. */
export type Info = components["schemas"]["Info"];

/** Una página del feed de una zona, de lo más nuevo a lo más viejo. */
export interface FeedPage {
  /** Publicaciones con la firma ya comprobada. */
  events: SignedEvent[];
  /** Con qué pedir la página siguiente. Ausente si no hay más. */
  next?: string;
}

export interface FeedOptions {
  /** `next` de la página anterior. */
  cursor?: string;
  /** Publicaciones por página, hasta 50. */
  limit?: number;
}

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
  /** Publicaciones de una zona, de cualquier nivel. */
  feed(zone: string, options?: FeedOptions, signal?: AbortSignal): Promise<FeedPage>;
  /**
   * Todas las zonas en las que se puede publicar sin destacar (`docs/07` R5). Es lo que
   * `createZoneFinder` pide en `crowded`: van juntas para no decir cuál interesa.
   */
  openZones(signal?: AbortSignal): Promise<readonly string[]>;
  /** Envía un evento firmado. Repetir el mismo no lo duplica. */
  publish(event: string, signal?: AbortSignal): Promise<Published>;
  /**
   * Sube una imagen, antes de publicar lo que la usa. `sign` es la de `createKeyring`: el
   * permiso vale un minuto y solo para esta imagen. Repetirla no la duplica.
   */
  uploadImage(image: PreparedImage, sign: Keyring["sign"], signal?: AbortSignal): Promise<void>;
  /** Una imagen publicada, ya comprobada contra su `cid`. */
  image(cid: string, signal?: AbortSignal): Promise<Blob>;
}

const DEFAULT_TIMEOUT_MS = 15_000;
/** Ninguna respuesta de hoy se acerca. Evita que una pasarela llene la memoria. */
const MAX_RESPONSE_BYTES = 1024 * 1024;
/** Una imagen de 5 MB con una conexión lenta. */
const IMAGE_TIMEOUT_MS = 120_000;
const MAX_IMAGE_BYTES = 5 * 1024 * 1024;

export function createGatewayClient(options: GatewayOptions): GatewayClient {
  const { baseUrl, call } = createHttp({
    baseUrl: options.baseUrl,
    timeoutMs: options.timeoutMs ?? DEFAULT_TIMEOUT_MS,
    maxResponseBytes: MAX_RESPONSE_BYTES,
  });
  const images = createHttp({
    baseUrl: options.baseUrl,
    timeoutMs: options.timeoutMs ?? IMAGE_TIMEOUT_MS,
    maxResponseBytes: MAX_IMAGE_BYTES,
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

    async feed(zone, { cursor, limit } = {}, signal) {
      const path: keyof paths = "/v1/feed";
      const query = new URLSearchParams({ zone });
      if (cursor !== undefined) query.set("cursor", cursor);
      if (limit !== undefined) query.set("limit", String(limit));
      const answer = await call(`${path}?${query.toString()}`, {}, signal);
      const page = parseJson(answer.bytes);
      if (!isFeedPage(page)) throw invalidResponse();
      const encoder = new TextEncoder();
      const events = await Promise.all(page.events.map((e) => receiveEvent(encoder.encode(e))));
      if (events.some((e) => e.kind !== "post.create")) throw invalidResponse();
      return page.next === undefined ? { events } : { events, next: page.next };
    },

    async openZones(signal) {
      const path: keyof paths = "/v1/zones/open";
      const open = parseJson((await call(path, {}, signal)).bytes);
      if (!isRecord(open) || !isStrings(open["zones"])) throw invalidResponse();
      return open["zones"];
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

    async uploadImage({ cid, digest, bytes }, sign, signal) {
      const permission = await sign({
        kind: "auth.request",
        created_at: Math.floor(Date.now() / 1000),
        tags: [],
        content: { purpose: "media_upload", nonce: digest },
      });
      const headers = {
        authorization: `Social ${permission}`,
        "content-type": "application/octet-stream",
      };
      await images.call(mediaPath(cid), { method: "PUT", headers, body: bytes }, signal);
    },

    async image(cid, signal) {
      await initCore();
      const { bytes } = await images.call(mediaPath(cid), {}, signal);
      try {
        return new Blob([new Uint8Array(bytes)], { type: checkImage(bytes, cid) });
      } catch (err) {
        throw invalidResponse(err);
      }
    },
  };
}

function mediaPath(cid: string): string {
  const path: keyof paths = "/v1/media/{cid}";
  return path.replace("{cid}", encodeURIComponent(cid));
}

function isStrings(value: unknown): value is string[] {
  return Array.isArray(value) && value.every((v) => typeof v === "string");
}

function isFeedPage(value: unknown): value is components["schemas"]["FeedPage"] {
  if (!isRecord(value) || !isStrings(value["events"])) return false;
  const { next } = value;
  return next === undefined || typeof next === "string";
}

function isInfo(value: unknown): value is Info {
  if (!isRecord(value) || !isRecord(value["limits"])) return false;
  const { protocol_versions: versions, registry_keys: keys, catalog_version: catalog } = value;
  return (
    typeof value["gateway_version"] === "string" &&
    Array.isArray(versions) &&
    versions.every((v) => Number.isSafeInteger(v)) &&
    isStrings(keys) &&
    Number.isSafeInteger(value["limits"]["max_event_bytes"]) &&
    Number.isSafeInteger(value["limits"]["max_tags"]) &&
    (catalog === undefined || typeof catalog === "string")
  );
}
