import type { Zone } from "@social/core/zones";

import type { GatewayClient, Surroundings } from "../client.ts";
import { toEntries } from "../entries.ts";
import { GatewayError } from "../errors.ts";
import type { ModAction } from "../mod-actions.ts";
import { readPost, type FeedPost } from "../posts.ts";
import { isInside } from "../zone-ladder.ts";
import { zoneName } from "../zone-search.ts";

/**
 * Lo que enseñan las páginas públicas (ADR-066). Lo prepara el servidor de la web, con las
 * mismas comprobaciones que la app, y son datos simples para mandarlos a la página.
 */

export interface PublicAuthor {
  account: string;
  /** Falta si no se ha puesto ninguno. */
  name?: string | undefined;
  avatar?: string | undefined;
}

export interface PublicPost {
  post: FeedPost;
  author: PublicAuthor;
  level?: 1 | 2 | 3 | undefined;
  place?: string | undefined;
  /** A qué responde, si no es a la primera. */
  answers?: PublicAuthor | "gone" | "moderated" | "missing" | undefined;
  /** Quien la republicó, si sale por eso. */
  by?: PublicAuthor | undefined;
}

type Why = Pick<ModAction, "action" | "reason">;

export interface PublicThread {
  /** La que abre la conversación. */
  rootId: string;
  root: PublicPost | undefined;
  /** Por qué falta la primera. */
  absent: "gone" | "missing" | Why | undefined;
  replies: readonly PublicPost[];
  next: string | undefined;
}

export interface PublicAccount {
  author: PublicAuthor;
  bio: string;
  level: 1 | 2 | 3 | undefined;
  followers: number;
  suspended: ModAction["reason"] | undefined;
  posts: readonly PublicPost[];
  next: string | undefined;
}

/** Con qué se buscan los nombres de las zonas. */
export interface Places {
  zones: readonly Zone[];
  locale: string;
}

const THREAD_PAGE = 50;
const ACCOUNT_PAGE = 20;
const ID = /^[0-9a-f]{64}$/;

/** Nada si no existe o la dirección está mal escrita. */
async function ifFound<T>(id: string, read: () => Promise<T>): Promise<T | undefined> {
  if (!ID.test(id)) return undefined;
  try {
    return await read();
  } catch (err) {
    if (err instanceof GatewayError && err.code === "E_NOT_FOUND") return undefined;
    throw err;
  }
}

const pageOf = (limit: number, cursor: string | undefined) =>
  cursor === undefined ? { limit } : { limit, cursor };

function authorOf({ authors }: Pick<Surroundings, "authors">, account: string): PublicAuthor {
  const profile = authors.get(account);
  return { account, name: profile?.name, avatar: profile?.avatar };
}

const nameOf = ({ zones, locale }: Places, id: string) => {
  const zone = zones.find((z) => z.id === id);
  return zone && zoneName(zone, locale);
};

/** Una conversación, se pregunte por la publicación que se pregunte. */
export function readThread(
  gateway: Pick<GatewayClient, "thread">,
  places: Places,
  id: string,
  cursor?: string,
): Promise<PublicThread | undefined> {
  return ifFound(id, async () => {
    const page = await gateway.thread(id, pageOf(THREAD_PAGE, cursor));
    const sent = [...page.path, ...page.replies].map(readPost).filter((p) => p !== undefined);
    const asked = sent.find((post) => post.id === id);
    const rootId = asked?.reply?.root ?? sent[0]?.reply?.root ?? id;
    // Lo de otra conversación no se cuela en esta, y solo su cuenta borra lo suyo (I-9).
    const all = new Map(
      sent.filter((p) => (p.reply?.root ?? p.id) === rootId).map((p) => [p.id, p] as const),
    );
    const graves = new Map(page.deleted.map((e) => [e.content["target"], e.account] as const));
    const isGone = (post: string) => {
      const signer = graves.get(post);
      return signer !== undefined && (all.get(post)?.account ?? signer) === signer;
    };
    const taken = (post: string) =>
      all.has(post) ? undefined : page.moderated.find((m) => m.target === post);

    const first = isGone(rootId) ? undefined : all.get(rootId);
    const answers = ({ reply }: FeedPost): PublicPost["answers"] => {
      if (reply === undefined || reply.to === rootId) return undefined;
      if (isGone(reply.to)) return "gone";
      const parent = all.get(reply.to);
      if (parent !== undefined) return authorOf(page, parent.account);
      return taken(reply.to) === undefined ? "missing" : "moderated";
    };
    const show = (post: FeedPost): PublicPost => {
      const near =
        first === undefined ||
        isInside(places.zones, post.zone, first.zone) ||
        isInside(places.zones, first.zone, post.zone);
      return {
        post: near ? post : { ...post, mode: "remote" },
        author: authorOf(page, post.account),
        level: page.info.get(post.id)?.level,
        place:
          post.id !== rootId && post.zone === first?.zone ? undefined : nameOf(places, post.zone),
        answers: answers(post),
      };
    };
    const why = taken(rootId);
    return {
      rootId,
      root: first && show(first),
      absent:
        first !== undefined
          ? undefined
          : isGone(rootId)
            ? "gone"
            : why === undefined
              ? "missing"
              : { action: why.action, reason: why.reason },
      replies: [...all.values()]
        .filter((post) => post.reply !== undefined && !isGone(post.id))
        .sort((a, b) => a.createdAt - b.createdAt || (a.id < b.id ? -1 : 1))
        .map(show),
      next: page.next,
    };
  });
}

/** Una cuenta y lo que publica. */
export function readAccount(
  gateway: Pick<GatewayClient, "account" | "accountEvents">,
  places: Places,
  account: string,
  cursor?: string,
): Promise<PublicAccount | undefined> {
  return ifFound(account, async () => {
    const [about, page] = await Promise.all([
      gateway.account(account),
      gateway.accountEvents(account, pageOf(ACCOUNT_PAGE, cursor)),
    ]);
    const { profile } = about;
    return {
      author: { account, name: profile?.name, avatar: profile?.avatar },
      bio: profile?.bio ?? "",
      level: about.level,
      followers: about.followers,
      suspended: about.suspended?.reason,
      posts: toEntries(page, (from) => from === account).map(({ post, by }) => ({
        post,
        author: authorOf(page, post.account),
        level: page.info.get(post.id)?.level,
        place: nameOf(places, post.zone),
        by: by === undefined ? undefined : authorOf(page, by),
      })),
      next: page.next,
    };
  });
}
