import type { ZoneMode } from "@social/ui";

import type { SignedEvent } from "./events.ts";

/** Una publicación, lista para enseñarla. */
export interface FeedPost {
  id: string;
  account: string;
  text: string;
  lang: string;
  /** En milisegundos. */
  createdAt: number;
  zone: string;
  mode: ZoneMode;
  /** `cid` de sus fotos, hasta 4. */
  media: readonly string[];
  /** A qué responde, y la primera de esa conversación. Faltan si no es una respuesta. */
  reply: { to: string; root: string } | undefined;
}

const MODES: readonly unknown[] = ["home", "live", "remote"] satisfies ZoneMode[];
const MAX_MEDIA = 4;

/**
 * Lee un `post.create`. Nada si su contenido no tiene la forma del protocolo: la firma dice
 * quién lo escribió, no que esté bien hecho (I-9).
 */
export function readPost(event: SignedEvent): FeedPost | undefined {
  const { id, account, created_at, content } = event;
  const { text, lang, zone, media = [], reply_to: to, root } = content;
  if (event.kind !== "post.create") return undefined;
  if (typeof text !== "string" || typeof lang !== "string") return undefined;
  if (typeof zone !== "object" || zone === null) return undefined;
  const { id: zoneId, mode } = zone as Partial<Record<string, unknown>>;
  if (typeof zoneId !== "string" || !MODES.includes(mode)) return undefined;
  if (!Array.isArray(media) || media.length > MAX_MEDIA) return undefined;
  if (!media.every((cid): cid is string => typeof cid === "string")) return undefined;
  const isRoot = to === undefined && root === undefined;
  if (!isRoot && (typeof to !== "string" || typeof root !== "string")) return undefined;
  return {
    id,
    account,
    text,
    lang,
    createdAt: created_at * 1000,
    zone: zoneId,
    mode: mode as ZoneMode,
    media,
    reply: typeof to === "string" && typeof root === "string" ? { to, root } : undefined,
  };
}
