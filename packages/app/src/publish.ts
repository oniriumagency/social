import { initCore } from "@social/core";
import type { ZoneMode } from "@social/ui";

import type { FeedOptions, GatewayClient, Mine, TimelinePage } from "./client.ts";
import type { Device } from "./devices.ts";
import { GatewayError, KeyringError } from "./errors.ts";
import { receiveEvent } from "./events.ts";
import type { PreparedImage } from "./images.ts";
import type { Keyring } from "./keyring.ts";
import { readPost, type FeedPost } from "./posts.ts";
import type { Profile } from "./profiles.ts";

export interface PostDraft {
  text: string;
  /** Idioma en que se escribe. */
  lang: string;
  zone: { id: string; mode: ZoneMode };
  images: readonly PreparedImage[];
  /** A qué responde, y la primera de esa conversación. */
  reply?: { to: string; root: string } | undefined;
}

export interface ProfileDraft {
  name: string;
  bio: string;
  /** Una foto nueva, el `cid` de la que ya tenía o nada. */
  avatar: PreparedImage | string | undefined;
  /** `createdAt` del perfil que se cambia: el nuevo tiene que ser posterior. */
  after?: number | undefined;
}

/** Por qué se reporta. Son los códigos de `reason` (ADR-059). */
export const REPORT_REASONS = [
  "spam",
  "scam",
  "impersonation",
  "harassment",
  "violence",
  "private_info",
  "sexual",
  "minors",
  "other",
] as const;
export type ReportReason = (typeof REPORT_REASONS)[number];

export interface Report {
  /** El `id` de una publicación, o una cuenta. */
  target: string;
  reason: ReportReason;
  /** Lo que quiera contar quien reporta. */
  note: string;
}

export interface Publisher {
  /**
   * Sube las fotos, firma y publica. Si falla la conexión, repetir el mismo borrador no lo
   * duplica.
   */
  publish(draft: PostDraft): Promise<FeedPost>;
  /** Pone o quita un «me gusta». */
  like(target: string, value: boolean): Promise<void>;
  /** Republica y devuelve el `id` de la republicación, que es lo que se borra para deshacerla. */
  repost(target: string): Promise<string>;
  /** Borra una publicación o una republicación propia. Si ya no estaba, también vale. */
  remove(target: string): Promise<void>;
  /** Sigue a una cuenta o deja de seguirla. */
  follow(target: string, value: boolean): Promise<void>;
  /** Reporta una publicación o una cuenta a quien modera. */
  report(report: Report): Promise<void>;
  /** Quita el permiso a otro dispositivo. Pide huella o PIN, o la frase. */
  revoke(device: Pick<Device, "id" | "grantedAt">, phrase?: string): Promise<void>;
  /** Cambia el perfil entero. */
  saveProfile(draft: ProfileDraft): Promise<Profile>;
  /** A quién sigue esta cuenta. */
  following(signal?: AbortSignal): Promise<readonly string[]>;
  /** Lo que publica la gente que sigue. */
  followingFeed(options?: FeedOptions, signal?: AbortSignal): Promise<TimelinePage>;
  /** Lo que esta cuenta ya hizo, desde cualquier navegador. */
  mine(signal?: AbortSignal): Promise<Mine>;
}

export interface PublisherOptions {
  gateway: GatewayClient;
  keyring: Keyring;
  /** Hora actual, en segundos. */
  now?: () => number;
}

/** La pasarela acepta fechas de hasta 10 minutos antes (`docs/06` §3). */
const RESEND_SECONDS = 8 * 60;

/** Letras de una publicación, como mucho (`docs/06` §4). */
export const MAX_LETTERS = 500;
/** Letras del nombre y de la descripción de un perfil, como mucho. */
export const MAX_NAME = 50;
export const MAX_BIO = 300;
/** Letras de lo que se cuenta al reportar, como mucho. */
export const MAX_NOTE = 500;

/** El texto tal como se publica: sin espacios alrededor y en la forma que pide el protocolo. */
export const cleanText = (text: string): string => text.trim().normalize("NFC");

/** Letras tal como las ve una persona: un emoji compuesto cuenta como una. */
export function countLetters(text: string): number {
  return [...new Intl.Segmenter().segment(cleanText(text))].length;
}

export function createPublisher({ gateway, keyring, ...options }: PublisherOptions): Publisher {
  const now = options.now ?? (() => Math.floor(Date.now() / 1000));
  /** El permiso de este navegador que ya tiene la pasarela. */
  let granted: { grant: string; sent: Promise<unknown> } | undefined;
  /** Lo firmado cuya respuesta no llegó: puede que ya esté publicado. */
  let pending: { key: string; at: number; event: string } | undefined;

  /** Hora del último cambio de cada cosa: dos del mismo segundo no tendrían orden. */
  const changedAt = new Map<string, number>();
  function nextTime(what: string, after = 0): number {
    const at = Math.max(now(), Math.max(after, changedAt.get(what) ?? 0) + 1);
    changedAt.set(what, at);
    return at;
  }

  /** Firma y envía un evento que se puede repetir sin daño. */
  async function send(
    kind: string,
    at: number,
    content: Readonly<Record<string, string | boolean>>,
  ) {
    await initCore();
    await grant();
    const event = await keyring.sign({ kind, created_at: at, tags: [], content });
    try {
      return (await gateway.publish(event)).id;
    } catch (err) {
      if (err instanceof GatewayError && !err.retryable) granted = undefined;
      throw err;
    }
  }

  async function grant(): Promise<string> {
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
  }

  return {
    async like(target, value) {
      const at = nextTime(`like ${target}`);
      await send("reaction.set", at, { target, value: value ? "like" : "" });
    },

    async follow(target, value) {
      const at = nextTime(`follow ${target}`);
      await send("follow.set", at, { target_account: target, value });
    },

    async report({ target, reason, note }) {
      const clean = cleanText(note);
      await send("report.create", nextTime(`report ${target}`), {
        target,
        reason,
        ...(clean === "" ? {} : { note: clean }),
      });
    },

    async revoke({ id, grantedAt }, phrase) {
      // Un permiso con la hora adelantada también tiene que quedar anulado.
      const event = await keyring.revoke(id, Math.max(now(), grantedAt), phrase);
      await gateway.publish(event);
    },

    async saveProfile({ name, bio, avatar, after }) {
      await initCore();
      const account = await grant();
      if (typeof avatar === "object") await gateway.uploadImage(avatar, keyring.sign);
      const cid = typeof avatar === "object" ? avatar.cid : avatar;
      const clean = { name: cleanText(name), bio: cleanText(bio) };
      const at = nextTime("profile", after);
      await send("account.profile", at, {
        name: clean.name,
        ...(clean.bio === "" ? {} : { bio: clean.bio }),
        ...(cid === undefined ? {} : { avatar: cid }),
      });
      return { account, ...clean, avatar: cid, createdAt: at };
    },

    repost: (target) => send("post.repost", now(), { target }),

    async remove(target) {
      try {
        await send("post.delete", now(), { target });
      } catch (err) {
        if (!(err instanceof GatewayError && err.code === "E_TARGET_UNKNOWN")) throw err;
      }
    },

    async mine(signal) {
      await initCore();
      await grant();
      return gateway.mine(keyring.sign, now(), signal);
    },

    async following(signal) {
      await initCore();
      await grant();
      return gateway.following(keyring.sign, now(), signal);
    },

    async followingFeed(options, signal) {
      await initCore();
      await grant();
      return gateway.followingFeed(keyring.sign, now(), options, signal);
    },

    async publish({ text, lang, zone, images, reply }) {
      await initCore();
      const account = await grant();
      const content = {
        text: cleanText(text),
        lang,
        zone: { id: zone.id, mode: zone.mode },
        ...(images.length === 0 ? {} : { media: images.map(({ cid }) => cid) }),
        ...(reply === undefined ? {} : { reply_to: reply.to, root: reply.root }),
      };
      const key = JSON.stringify([account, content]);
      if (pending?.key !== key || now() - pending.at > RESEND_SECONDS) {
        for (const image of images) await gateway.uploadImage(image, keyring.sign);
        const at = now();
        const draft = { kind: "post.create", created_at: at, tags: [], content };
        pending = { key, at, event: await keyring.sign(draft) };
      }
      const { event } = pending;
      try {
        await gateway.publish(event);
      } catch (err) {
        // Rechazado: no está publicado, y repetirlo daría lo mismo.
        if (err instanceof GatewayError && !err.retryable) {
          granted = undefined;
          pending = undefined;
        }
        throw err;
      }
      pending = undefined;
      const post = readPost(await receiveEvent(new TextEncoder().encode(event)));
      if (post === undefined) throw new GatewayError("E_SCHEMA", false);
      return post;
    },
  };
}
