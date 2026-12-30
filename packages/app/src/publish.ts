import { initCore } from "@social/core";
import type { ZoneMode } from "@social/ui";

import type { GatewayClient } from "./client.ts";
import { GatewayError, KeyringError } from "./errors.ts";
import { receiveEvent } from "./events.ts";
import type { PreparedImage } from "./images.ts";
import type { Keyring } from "./keyring.ts";
import { readPost, type FeedPost } from "./posts.ts";

export interface PostDraft {
  text: string;
  /** Idioma en que se escribe. */
  lang: string;
  zone: { id: string; mode: ZoneMode };
  images: readonly PreparedImage[];
}

export interface Publisher {
  /**
   * Sube las fotos, firma y publica. Si falla la conexión, repetir el mismo borrador no lo
   * duplica.
   */
  publish(draft: PostDraft): Promise<FeedPost>;
}

export interface PublisherOptions {
  gateway: GatewayClient;
  keyring: Keyring;
  /** Hora actual, en segundos. */
  now?: () => number;
}

/** La pasarela acepta fechas de hasta 10 minutos antes (`docs/06` §3). */
const RESEND_SECONDS = 8 * 60;

/** El texto tal como se publica: sin espacios alrededor y en la forma que pide el protocolo. */
export const cleanText = (text: string): string => text.trim().normalize("NFC");

/** Letras tal como las ve una persona: un emoji compuesto cuenta como una. */
export function countLetters(text: string): number {
  return [...new Intl.Segmenter().segment(cleanText(text))].length;
}

export function createPublisher({ gateway, keyring, ...options }: PublisherOptions): Publisher {
  const now = options.now ?? (() => Math.floor(Date.now() / 1000));
  /** El permiso de este navegador que ya tiene la pasarela. */
  let granted: string | undefined;
  /** Lo firmado cuya respuesta no llegó: puede que ya esté publicado. */
  let pending: { key: string; at: number; event: string } | undefined;

  async function grant(): Promise<string> {
    const keys = await keyring.status();
    if (keys === undefined) throw new KeyringError("E_KEYS_MISSING");
    if (keys.grant !== granted) {
      await gateway.publish(keys.grant);
      granted = keys.grant;
    }
    return keys.account;
  }

  return {
    async publish({ text, lang, zone, images }) {
      await initCore();
      const account = await grant();
      const content = {
        text: cleanText(text),
        lang,
        zone: { id: zone.id, mode: zone.mode },
        ...(images.length === 0 ? {} : { media: images.map(({ cid }) => cid) }),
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
