import { Button, Icon, Post, useTranslator } from "@social/ui";
import { useState, type ReactNode, type Ref } from "react";

import type { GatewayClient } from "../client.ts";
import type { FeedPost } from "../posts.ts";
import type { Publisher } from "../publish.ts";
import { Failure } from "../welcome/parts.tsx";
import type { Catalog } from "../zone-picker.tsx";
import { zoneName } from "../zone-search.ts";
import { Options } from "./options.tsx";
import type { Pages } from "./pages.ts";
import { Pictures } from "./picture.tsx";
import { threadHref } from "./places.ts";
import type { Social } from "./social.tsx";

export interface Entry {
  post: FeedPost;
  /** Quien la republicó, si se lee por eso. */
  by?: string | undefined;
}

/** Vuelve a dejar el foco en la publicación que se abrió. Falso si ya no está. */
export function focusPost(list: HTMLElement | null, id: string | undefined): boolean {
  if (id === undefined) return false;
  const link = list?.querySelector<HTMLElement>(`a[href="${threadHref(id)}"]`);
  link?.focus({ preventScroll: true });
  return link !== null && link !== undefined;
}

/** Publicaciones por páginas, con sus botones. */
export function PostList(props: {
  gateway: GatewayClient;
  publisher: Publisher;
  catalog: Catalog;
  social: Social;
  entries: readonly Entry[];
  pages: Pick<Pages<unknown>, "state" | "next" | "code"> & { more: () => void };
  /** Lo que se dice si no hay ninguna. */
  empty: ReactNode;
  /** La zona que se lee: no se repite en cada una. */
  at?: string;
  list: Ref<HTMLUListElement>;
  /** Se va a abrir una. */
  onOpened: (id: string) => void;
  go: (hash: string) => void;
  /** Hora actual, en segundos. */
  now: number;
}) {
  const t = useTranslator();
  const { gateway, catalog, social, pages } = props;
  /** La publicación de la que se ven las opciones. */
  const [asking, setAsking] = useState<string>();
  const nameOf = (id: string) => {
    const zone = catalog.zones.find((z) => z.id === id);
    return zone && zoneName(zone, t.locale);
  };
  const entries = props.entries.filter(({ post }) => !social.isRemoved(post.id));
  return (
    <>
      <ul ref={props.list} aria-label={t.text("feed.posts")}>
        {entries.map(({ post, by }) => (
          // También cuando se abre con el enlace de la publicación.
          <li
            key={post.id}
            onClickCapture={() => {
              props.onOpened(post.id);
            }}
          >
            {by === undefined ? null : (
              <p className="-mb-2.5 flex items-center gap-1.5 pt-3 text-sm wrap-anywhere text-muted">
                <Icon name="repost" size={15} />
                {t.text(social.isOwn(by) ? "post.youReposted" : "post.reposted", {
                  name: social.nameOf(by),
                })}
              </p>
            )}
            <Post
              now={props.now * 1000}
              post={{
                author: social.author(post),
                text: post.text,
                lang: post.lang,
                createdAt: post.createdAt,
                mode: post.mode,
                place: post.zone === props.at ? undefined : nameOf(post.zone),
              }}
              media={<Pictures gateway={gateway} cids={post.media} />}
              href={threadHref(post.id)}
              counts={social.counts(post.id)}
              liked={social.isLiked(post.id)}
              reposted={social.isReposted(post.id)}
              actions={{
                onReply: () => {
                  props.go(threadHref(post.id));
                },
                onLike: () => {
                  social.toggleLike(post.id);
                },
                onRepost: () => {
                  social.toggleRepost(post.id);
                },
                onMore: social.isOwn(post.account)
                  ? undefined
                  : () => {
                      setAsking(asking === post.id ? undefined : post.id);
                    },
              }}
            />
            {asking === post.id ? (
              <Options
                account={post.account}
                post={post.id}
                social={social}
                publisher={props.publisher}
                onClose={() => {
                  setAsking(undefined);
                }}
              />
            ) : null}
          </li>
        ))}
      </ul>
      <p role="status" className="py-4">
        {pages.state === "loading"
          ? t.text("feed.loading")
          : pages.state === "ready" && entries.length === 0
            ? props.empty
            : null}
      </p>
      <Failure code={pages.code} />
      {pages.state === "failed" || (pages.state === "ready" && pages.next !== undefined) ? (
        <Button kind="secondary" onClick={pages.more}>
          {t.text(pages.state === "failed" ? "action.retry" : "feed.more")}
        </Button>
      ) : null}
    </>
  );
}
