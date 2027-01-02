import { CoreError, eventId, Evidence, initCore, verifyEnvelope } from "@social/core";
import { checkImage } from "@social/core/images";

import { invalidResponse } from "./errors.ts";
import { receiveEvent } from "./events.ts";
import type { SignedEvent } from "./events.ts";
import type { components, paths } from "./generated/gateway.ts";
import { createHttp, isRecord, parseJson } from "./http.ts";
import type { PreparedImage } from "./images.ts";
import type { Keyring } from "./keyring.ts";
import { readModAction, REPORT_REASONS } from "./mod-actions.ts";
import type { ModAction, ReportReason } from "./mod-actions.ts";
import { readPost, type FeedPost } from "./posts.ts";
import { readProfile, type Profile } from "./profiles.ts";

/** Datos de la pasarela. */
export type Info = components["schemas"]["Info"];

/** Lo que se sabe de una publicación. */
export interface PostInfo {
  /** Nivel de la cuenta cuando la publicó, según los testigos de la lista. */
  level: 1 | 2 | 3;
  // Lo demás lo cuenta la pasarela, y no va firmado.
  replies: number;
  reposts: number;
  likes: number;
}

/** Lo que acompaña a unas publicaciones. */
export interface Surroundings {
  /** Por publicación. */
  info: ReadonlyMap<string, PostInfo>;
  /** Perfiles por cuenta, con la firma ya comprobada. Puede faltar alguno. */
  authors: ReadonlyMap<string, Profile>;
}

/** Una página de una conversación. */
export interface ThreadPage extends Surroundings {
  /** El camino hasta la publicación pedida. Vacío en las páginas siguientes. */
  path: SignedEvent[];
  /** Las respuestas, de la más vieja a la más nueva. */
  replies: SignedEvent[];
  /** Los `post.delete` de lo que falta. */
  deleted: SignedEvent[];
  /** Lo que falta porque se ocultó o se retiró, y por qué. */
  moderated: ModAction[];
  next?: string;
}

/** Lo que ha hecho esta cuenta con las publicaciones: las 1000 últimas de cada. */
export interface Mine {
  likes: readonly string[];
  /** `id` es el `post.repost`, y `target`, lo que cita. */
  reposts: readonly { id: string; target: string }[];
}

/** Lo que se cuenta de una cuenta. Los seguidores los cuenta la pasarela. */
export interface AccountInfo {
  /** Falta si no ha escrito ninguno. */
  profile: Profile | undefined;
  /** El que le da hoy la lista. Falta si no tiene ninguno vigente. */
  level: 1 | 2 | 3 | undefined;
  followers: number;
  /** La suspensión que tiene ahora, si tiene. */
  suspended: ModAction | undefined;
}

/** Algo que la gente reportó. Nunca dice quién. */
export interface Reported {
  /** La publicación o la cuenta. */
  target: string;
  /** La cuenta reportada, o la de quien publicó. */
  account: string;
  /** Falta si lo reportado es la cuenta. */
  post: FeedPost | undefined;
  /** El perfil de esa cuenta, y el `id` de su evento, que es lo que se retira. */
  profile: (Profile & { id: string }) | undefined;
  /** Cuántas cuentas distintas lo reportaron. */
  people: number;
  /** Cuántas por cada motivo, de más a menos. */
  reasons: readonly { reason: ReportReason; people: number }[];
  /** Lo que contaron las más recientes. */
  notes: readonly string[];
  /** Cuándo llegó el reporte más viejo, en segundos. */
  since: number;
}

/** Lo que espera a quien modera. */
export interface ReportQueue {
  items: readonly Reported[];
  /** Cuántas cosas esperan en total: puede haber más de las que vienen. */
  waiting: number;
}

/** Algo oculto, suspendido o bloqueado, que se puede deshacer. */
export interface InForce {
  action: ModAction;
  /** La publicación oculta. */
  post: FeedPost | undefined;
}

export interface ModerationPage {
  actions: readonly InForce[];
  next?: string;
}

/** Lo que publican y republican unas cuentas, de lo más nuevo a lo más viejo. */
export interface TimelinePage extends Surroundings {
  /** Publicaciones (`post.create`) y republicaciones (`post.repost`). */
  events: SignedEvent[];
  /** Las publicaciones que citan esas republicaciones. */
  reposted: SignedEvent[];
  next?: string;
}

/** Una página del feed de una zona, de lo más nuevo a lo más viejo. */
export interface FeedPage extends Surroundings {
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
  /** Llaves públicas de los testigos de la lista que trae la app (ADR-065). */
  witnesses: readonly string[];
  /** Lo que se espera por una respuesta, en milisegundos. */
  timeoutMs?: number;
  /** Solo en el servidor de la web: por cuenta de quién pide, para el límite de frecuencia. */
  forwardedFor?: string | undefined;
}

export interface GatewayClient {
  readonly baseUrl: string;
  info(signal?: AbortSignal): Promise<Info>;
  /** Un evento, con la firma ya comprobada, pero no quién firma por la cuenta ni su nivel. */
  event(id: string, signal?: AbortSignal): Promise<SignedEvent>;
  /** Publicaciones de una zona, de cualquier nivel. */
  feed(zone: string, options?: FeedOptions, signal?: AbortSignal): Promise<FeedPage>;
  /** La conversación de una publicación. */
  thread(id: string, options?: FeedOptions, signal?: AbortSignal): Promise<ThreadPage>;
  /** Quién dice ser una cuenta. */
  account(id: string, signal?: AbortSignal): Promise<AccountInfo>;
  /** Lo que publica y republica una cuenta, sin sus respuestas. */
  accountEvents(id: string, options?: FeedOptions, signal?: AbortSignal): Promise<TimelinePage>;
  /**
   * Los `device.grant` y `device.revoke` de una cuenta, firmados por ella. Los entiende
   * `readDevices`.
   */
  devices(id: string, signal?: AbortSignal): Promise<readonly SignedEvent[]>;
  /**
   * Lo que le gusta a esta cuenta y lo que ha republicado. Solo lo puede leer ella: `sign` es
   * la de `createKeyring`, y `at`, la hora actual en segundos.
   */
  mine(sign: Keyring["sign"], at: number, signal?: AbortSignal): Promise<Mine>;
  /** A quién sigue esta cuenta. Solo lo puede leer ella, como `mine`. */
  following(sign: Keyring["sign"], at: number, signal?: AbortSignal): Promise<readonly string[]>;
  /** Lo que publica la gente que sigue. Solo lo puede leer ella, como `mine`. */
  followingFeed(
    sign: Keyring["sign"],
    at: number,
    options?: FeedOptions,
    signal?: AbortSignal,
  ): Promise<TimelinePage>;
  /** Lo reportado. Solo para quien modera; el permiso se firma como en `mine`. */
  reports(sign: Keyring["sign"], at: number, signal?: AbortSignal): Promise<ReportQueue>;
  /** Lo que la moderación mantiene oculto, suspendido o bloqueado. Solo para quien modera. */
  moderation(
    sign: Keyring["sign"],
    at: number,
    options?: FeedOptions,
    signal?: AbortSignal,
  ): Promise<ModerationPage>;
  /** Borra los reportes sobre algo. El permiso es el de `Keyring.dismissReports`. */
  dismissReports(target: string, permission: string): Promise<void>;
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
const MAX_RESPONSE_BYTES = 2 * 1024 * 1024;
/** Una imagen de 5 MB con una conexión lenta. */
const IMAGE_TIMEOUT_MS = 120_000;
/** Un permiso dura 90 días: nadie llega a tantos sin querer. */
const MAX_DEVICE_PAGES = 20;
const MAX_IMAGE_BYTES = 5 * 1024 * 1024;

export function createGatewayClient(options: GatewayOptions): GatewayClient {
  const { baseUrl, call } = createHttp({
    baseUrl: options.baseUrl,
    timeoutMs: options.timeoutMs ?? DEFAULT_TIMEOUT_MS,
    maxResponseBytes: MAX_RESPONSE_BYTES,
    forwardedFor: options.forwardedFor,
  });
  const images = createHttp({
    baseUrl: options.baseUrl,
    timeoutMs: options.timeoutMs ?? IMAGE_TIMEOUT_MS,
    maxResponseBytes: MAX_IMAGE_BYTES,
    forwardedFor: options.forwardedFor,
  });

  /**
   * Lee una respuesta con sus comprobantes. Los que no valen se pasan por alto: lo que dependa
   * de ellos no se enseñará.
   */
  async function proven<T>(proofs: unknown, read: (evidence: Evidence) => Promise<T>): Promise<T> {
    if (!isRecord(proofs)) throw invalidResponse();
    const { grants, entries } = proofs;
    if (!isStrings(grants) || !isStrings(entries)) throw invalidResponse();
    await initCore();
    const evidence = new Evidence(options.witnesses);
    try {
      for (const grant of grants) holds(() => evidence.addGrant(encoder.encode(grant)));
      for (const entry of entries) holds(() => evidence.addEntry(encoder.encode(entry)));
      return await read(evidence);
    } finally {
      evidence.free();
    }
  }

  async function receiveTimeline(page: unknown): Promise<TimelinePage> {
    if (!isPage(page)) throw invalidResponse();
    const { events: sent, reposted: cited } = page;
    if (!isStrings(sent) || !isStrings(cited)) throw invalidResponse();
    return proven(page["proofs"], async (evidence) => {
      const events = await receiveAll(sent, ["post.create", "post.repost"], evidence);
      const reposted = await receiveAll(cited, ["post.create"], evidence);
      const around = await surroundings(page, [...events, ...reposted], evidence);
      return { events, reposted, ...around, ...nextOf(page) };
    });
  }

  /** La cabecera con el permiso de una petición. */
  async function permit(sign: Keyring["sign"], at: number, purpose: string, nonce: string) {
    const content = { purpose, nonce };
    const permission = await sign({ kind: "auth.request", created_at: at, tags: [], content });
    return { authorization: `Social ${permission}` };
  }

  /** Lee algo que solo se le entrega a la propia cuenta. */
  async function readOwn(
    path: string,
    purpose: string,
    sign: Keyring["sign"],
    at: number,
    signal?: AbortSignal,
  ): Promise<unknown> {
    // Lo que ata el permiso es `purpose`: aquí el `nonce` no significa nada.
    const headers = await permit(sign, at, purpose, "0".repeat(64));
    return parseJson((await call(path, { headers }, signal)).bytes);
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

    async feed(zone, options = {}, signal) {
      const path: keyof paths = "/v1/feed";
      const query = pageQuery(options, { zone });
      const answer = await call(`${path}?${query.toString()}`, {}, signal);
      const page = parseJson(answer.bytes);
      if (!isPage(page)) throw invalidResponse();
      const { events: sent } = page;
      if (!isStrings(sent)) throw invalidResponse();
      return proven(page["proofs"], async (evidence) => {
        const events = await receiveAll(sent, ["post.create"], evidence);
        return { events, ...(await surroundings(page, events, evidence)), ...nextOf(page) };
      });
    },

    async thread(id, options = {}, signal) {
      const path: keyof paths = "/v1/events/{id}/thread";
      const url = path.replace("{id}", encodeURIComponent(id));
      const answer = await call(`${url}?${pageQuery(options).toString()}`, {}, signal);
      const page = parseJson(answer.bytes);
      if (!isPage(page)) throw invalidResponse();
      const { path: above, replies, deleted, moderated } = page;
      if (!isStrings(above) || !isStrings(replies)) throw invalidResponse();
      if (!isStrings(deleted) || !isStrings(moderated)) throw invalidResponse();
      return proven(page["proofs"], async (evidence) => {
        const posts = ["post.create"];
        const shown = {
          path: await receiveAll(above, posts, evidence),
          replies: await receiveAll(replies, posts, evidence),
        };
        return {
          ...shown,
          deleted: await receiveAll(deleted, ["post.delete"], evidence),
          moderated: await Promise.all(moderated.map(receiveModAction)),
          ...(await surroundings(page, [...shown.path, ...shown.replies], evidence)),
          ...nextOf(page),
        };
      });
    },

    async account(id, signal) {
      const path: keyof paths = "/v1/accounts/{account}";
      const url = path.replace("{account}", encodeURIComponent(id));
      const about = parseJson((await call(url, {}, signal)).bytes);
      if (!isRecord(about)) throw invalidResponse();
      const { profile: raw, followers, suspended: stopped } = about;
      if (!isCount(followers)) throw invalidResponse();
      const suspended = stopped === undefined ? undefined : await receiveModAction(stopped);
      if (suspended !== undefined && (suspended.action !== "suspend" || suspended.target !== id)) {
        throw invalidResponse();
      }
      const event = raw === undefined ? undefined : await receiveProfile(raw, id);
      return proven(about["proofs"], async (evidence) => {
        const profile = event && isProven(event, evidence) ? readProfile(event) : undefined;
        const level = evidence.level(id, Math.floor(Date.now() / 1000));
        return Promise.resolve({ profile, level, followers, suspended });
      });
    },

    async accountEvents(id, options = {}, signal) {
      const path: keyof paths = "/v1/accounts/{account}/events";
      const url = path.replace("{account}", encodeURIComponent(id));
      const answer = await call(`${url}?${pageQuery(options).toString()}`, {}, signal);
      const page = await receiveTimeline(parseJson(answer.bytes));
      if (page.events.some(({ account }) => account !== id)) throw invalidResponse();
      return page;
    },

    async devices(id, signal) {
      const path: keyof paths = "/v1/accounts/{account}/devices";
      const url = path.replace("{account}", encodeURIComponent(id));
      const all: SignedEvent[] = [];
      let cursor: string | undefined;
      for (let pages = 0; pages < MAX_DEVICE_PAGES; pages += 1) {
        const query = pageQuery({ limit: 50, ...(cursor === undefined ? {} : { cursor }) });
        const page = parseJson((await call(`${url}?${query.toString()}`, {}, signal)).bytes);
        if (!isRecord(page) || !isStrings(page["events"])) throw invalidResponse();
        const { next } = page;
        if (next !== undefined && typeof next !== "string") throw invalidResponse();
        const events = await receiveAll(page["events"], ["device.grant", "device.revoke"]);
        // Los permisos los firma la propia cuenta, no un dispositivo suyo.
        if (events.some((e) => e.account !== id || e.signer !== id)) throw invalidResponse();
        all.push(...events);
        if (next === undefined) return all;
        cursor = next;
      }
      // A medias podría faltar que a alguno ya se le quitó el permiso.
      throw invalidResponse();
    },

    async following(sign, at, signal) {
      const path: keyof paths = "/v1/following";
      const answer = await readOwn(path, "read_following", sign, at, signal);
      if (!isRecord(answer) || !isStrings(answer["accounts"])) throw invalidResponse();
      return answer["accounts"];
    },

    async followingFeed(sign, at, options = {}, signal) {
      const path: keyof paths = "/v1/feed/following";
      const url = `${path}?${pageQuery(options).toString()}`;
      return receiveTimeline(await readOwn(url, "read_following_feed", sign, at, signal));
    },

    async mine(sign, at, signal) {
      const path: keyof paths = "/v1/mine";
      const mine = await readOwn(path, "read_mine", sign, at, signal);
      if (!isRecord(mine)) throw invalidResponse();
      const { likes, reposts } = mine;
      if (!isStrings(likes) || !Array.isArray(reposts)) throw invalidResponse();
      return {
        likes,
        reposts: reposts.map((repost: unknown) => {
          if (!isRecord(repost)) throw invalidResponse();
          const { id, target } = repost;
          if (typeof id !== "string" || typeof target !== "string") throw invalidResponse();
          return { id, target };
        }),
      };
    },

    async reports(sign, at, signal) {
      const path: keyof paths = "/v1/moderation/reports";
      const queue = await readOwn(path, "read_reports", sign, at, signal);
      if (!isRecord(queue) || !Array.isArray(queue["items"])) throw invalidResponse();
      const { items, waiting } = queue;
      if (!isCount(waiting)) throw invalidResponse();
      return { waiting, items: await Promise.all(items.map(receiveReported)) };
    },

    async moderation(sign, at, options = {}, signal) {
      const path: keyof paths = "/v1/moderation/actions";
      const url = `${path}?${pageQuery(options).toString()}`;
      const page = await readOwn(url, "read_moderation", sign, at, signal);
      if (!isRecord(page) || !Array.isArray(page["actions"])) throw invalidResponse();
      const { actions, next } = page;
      if (next !== undefined && typeof next !== "string") throw invalidResponse();
      return {
        actions: await Promise.all(actions.map(receiveInForce)),
        ...(next === undefined ? {} : { next }),
      };
    },

    async dismissReports(target, permission) {
      const path: keyof paths = "/v1/moderation/reports/{target}";
      const url = path.replace("{target}", encodeURIComponent(target));
      const headers = { authorization: `Social ${permission}` };
      await call(url, { method: "DELETE", headers });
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
      const at = Math.floor(Date.now() / 1000);
      const headers = {
        ...(await permit(sign, at, "media_upload", digest)),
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

const encoder = new TextEncoder();

/** Si `step` no lo rechaza el núcleo. */
function holds(step: () => void): boolean {
  try {
    step();
    return true;
  } catch (err) {
    if (err instanceof CoreError) return false;
    throw err;
  }
}

/** Si el dispositivo que lo firma tenía permiso y la cuenta, nivel. */
const isProven = (event: SignedEvent, evidence: Evidence): boolean =>
  // El núcleo vuelve a leerlo entero: el orden de los campos da igual.
  holds(() => evidence.check(encoder.encode(JSON.stringify(event))));

function isStrings(value: unknown): value is string[] {
  return Array.isArray(value) && value.every((v) => typeof v === "string");
}

function pageQuery({ cursor, limit }: FeedOptions, first: { zone?: string } = {}) {
  const query = new URLSearchParams(first);
  if (cursor !== undefined) query.set("cursor", cursor);
  if (limit !== undefined) query.set("limit", String(limit));
  return query;
}

/** Los campos que tienen todas las páginas de publicaciones. */
type Page = Record<string, unknown> &
  Pick<components["schemas"]["FeedPage"], "authors" | "next"> & {
    posts: unknown[];
  };

function isPage(value: unknown): value is Page {
  if (!isRecord(value) || !isStrings(value["authors"]) || !Array.isArray(value["posts"])) {
    return false;
  }
  const { next } = value;
  return next === undefined || typeof next === "string";
}

const nextOf = ({ next }: Page) => (next === undefined ? {} : { next });

/**
 * Con `evidence`, solo los que demuestra: una firma falsa es un engaño y falla todo, pero a lo
 * auténtico puede faltarle un comprobante, y basta con no enseñarlo.
 */
async function receiveAll(
  events: readonly string[],
  kinds: readonly string[],
  evidence?: Evidence,
): Promise<SignedEvent[]> {
  const received = await Promise.all(events.map((e) => receiveEvent(encoder.encode(e))));
  if (received.some((e) => !kinds.includes(e.kind))) throw invalidResponse();
  return evidence ? received.filter((event) => isProven(event, evidence)) : received;
}

async function receiveOne(event: unknown, kind: string): Promise<SignedEvent> {
  const [received] = typeof event === "string" ? await receiveAll([event], [kind]) : [];
  if (received === undefined) throw invalidResponse();
  return received;
}

async function receiveModAction(event: unknown): Promise<ModAction> {
  const action = readModAction(await receiveOne(event, "mod.action"));
  if (action === undefined) throw invalidResponse();
  return action;
}

/** El perfil de `account`: el auténtico de otra cuenta también es un engaño. */
async function receiveProfile(event: unknown, account: string): Promise<SignedEvent> {
  const received = await receiveOne(event, "account.profile");
  if (received.account !== account) throw invalidResponse();
  return received;
}

/** Una publicación, que tiene que ser la que se dice. */
async function receivePost(event: unknown, id: string): Promise<FeedPost> {
  const post = readPost(await receiveOne(event, "post.create"));
  if (post?.id !== id) throw invalidResponse();
  return post;
}

async function receiveReported(value: unknown): Promise<Reported> {
  if (!isRecord(value)) throw invalidResponse();
  const { target, people, reasons, notes, since } = value;
  if (typeof target !== "string" || !/^[0-9a-f]{64}$/.test(target)) throw invalidResponse();
  if (!isCount(people) || !isCount(since) || !isStrings(notes)) throw invalidResponse();
  if (!isRecord(reasons)) throw invalidResponse();
  const post = value["post"] === undefined ? undefined : await receivePost(value["post"], target);
  const account = post?.account ?? target;
  const written =
    value["profile"] === undefined ? undefined : await receiveProfile(value["profile"], account);
  const profile = written && readProfile(written);
  return {
    target,
    account,
    post,
    profile: written && profile && { ...profile, id: written.id },
    people,
    reasons: REPORT_REASONS.flatMap((reason) => {
      const count = reasons[reason];
      return isCount(count) && count > 0 ? [{ reason, people: count }] : [];
    }).sort((a, b) => b.people - a.people),
    notes,
    since,
  };
}

async function receiveInForce(value: unknown): Promise<InForce> {
  if (!isRecord(value)) throw invalidResponse();
  const action = await receiveModAction(value["action"]);
  const { post } = value;
  return { action, post: post === undefined ? undefined : await receivePost(post, action.target) };
}

async function surroundings(
  { posts, authors }: Page,
  shown: readonly SignedEvent[],
  evidence: Evidence,
): Promise<Surroundings> {
  const counts = new Map(posts.map(readCounts));
  const info = shown.flatMap((event): [string, PostInfo][] => {
    const counted = counts.get(event.id);
    const level = evidence.level(event.account, event.created_at);
    return counted && level ? [[event.id, { ...counted, level }]] : [];
  });
  const profiles = (await receiveAll(authors, ["account.profile"], evidence))
    .map(readProfile)
    .filter((profile) => profile !== undefined);
  return {
    info: new Map(info),
    authors: new Map(profiles.map((profile) => [profile.account, profile])),
  };
}

function readCounts(value: unknown): [string, Omit<PostInfo, "level">] {
  if (!isRecord(value)) throw invalidResponse();
  const { id, replies, reposts, likes } = value;
  if (typeof id !== "string") throw invalidResponse();
  if (!isCount(replies) || !isCount(reposts) || !isCount(likes)) throw invalidResponse();
  return [id, { replies, reposts, likes }];
}

function isCount(value: unknown): value is number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0;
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
