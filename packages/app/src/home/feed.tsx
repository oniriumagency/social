import type { Zone } from "@social/core/zones";
import { Button, Post, SCALES, useTranslator, ZoneHeader } from "@social/ui";
import { useEffect, useRef, useState } from "react";

import type { GatewayClient } from "../client.ts";
import { readPost, type FeedPost } from "../posts.ts";
import { codeOf } from "../welcome/errors.ts";
import { Failure } from "../welcome/parts.tsx";
import { isInside, ladder } from "../zone-ladder.ts";
import { Credits, ZoneSearch, type Catalog } from "../zone-picker.tsx";
import { zoneName } from "../zone-search.ts";
import { Pictures } from "./picture.tsx";
import type { Social } from "./social.tsx";

const PAGE = 20;

/** Qué se lee: `at`, dentro de la escalera de zonas que empieza en `base`. */
export interface View {
  base: string;
  at: string;
}

interface Pages {
  posts: readonly FeedPost[];
  /** Con qué pedir más. */
  next: string | undefined;
  state: "loading" | "ready" | "failed";
  code: string | undefined;
}

const EMPTY: Pages = { posts: [], next: undefined, state: "loading", code: undefined };

export function Feed(props: {
  gateway: GatewayClient;
  catalog: Catalog;
  home: string;
  view: View;
  onView: (view: View) => void;
  /** Lo que esta persona acaba de publicar: se ve sin esperar a la pasarela. */
  own: readonly FeedPost[];
  social: Social;
  /** Dónde se lee la conversación de una publicación. */
  threadHref: (id: string) => string;
  onOpen: (id: string) => void;
  /** Se está viendo. Al volver de una conversación, la lista sigue donde estaba. */
  active: boolean;
  /** Hora actual, en segundos. */
  now: () => number;
}) {
  const t = useTranslator();
  const { gateway, catalog, home, view, onView, social, active } = props;
  const { learn } = social;
  const { zones } = catalog;
  const [pages, setPages] = useState<Pages>(EMPTY);
  const [round, setRound] = useState(0);
  const [searching, setSearching] = useState(false);
  const more = useRef<AbortController>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  /** La publicación que se abrió: ahí vuelve el foco. */
  const opened = useRef<string>(undefined);
  const list = useRef<HTMLUListElement>(null);
  useEffect(() => {
    if (!active) return;
    const link =
      opened.current === undefined
        ? null
        : list.current?.querySelector<HTMLElement>(
            `a[href="${CSS.escape(props.threadHref(opened.current))}"]`,
          );
    opened.current = undefined;
    // Quien abre la lista por primera vez empieza por el título.
    if (link) link.focus({ preventScroll: true });
    else heading.current?.focus();
    // Solo al llegar.
  }, [active]);

  const read = async (cursor: string | undefined, signal: AbortSignal) => {
    const page = await gateway.feed(
      view.at,
      { limit: PAGE, ...(cursor === undefined ? {} : { cursor }) },
      signal,
    );
    // Una publicación de otro sitio, o de una zona que este catálogo no conoce, no se cuela
    // en esta zona (I-9).
    const posts = page.events
      .map(readPost)
      .filter((post) => post !== undefined)
      // Tampoco una respuesta: se leen en su conversación.
      .filter(({ zone, reply }) => reply === undefined && isInside(zones, zone, view.at));
    learn(page);
    return { posts, next: page.next };
  };

  useEffect(() => {
    const stop = new AbortController();
    more.current?.abort();
    setPages(EMPTY);
    read(undefined, stop.signal).then(
      (page) => {
        if (!stop.signal.aborted) setPages({ ...page, state: "ready", code: undefined });
      },
      (err: unknown) => {
        if (!stop.signal.aborted) setPages({ ...EMPTY, state: "failed", code: codeOf(err) });
      },
    );
    return () => {
      stop.abort();
      more.current?.abort();
    };
    // `read` solo depende de esto.
  }, [gateway, zones, view.at, round, learn]);

  const readMore = () => {
    const stop = new AbortController();
    more.current = stop;
    setPages({ ...pages, state: "loading", code: undefined });
    read(pages.next, stop.signal).then(
      ({ posts, next }) => {
        if (stop.signal.aborted) return;
        setPages({ posts: [...pages.posts, ...posts], next, state: "ready", code: undefined });
      },
      (err: unknown) => {
        if (!stop.signal.aborted) setPages({ ...pages, state: "failed", code: codeOf(err) });
      },
    );
  };

  const steps = ladder(zones, view.base);
  const at = steps.find(({ id }) => id === view.at);
  if (at === undefined) return null;
  const scaleOf = (zone: Zone) => SCALES[5 - zone.level] ?? "global";
  const nameOf = (id: string) => {
    const zone = zones.find((z) => z.id === id);
    return zone && zoneName(zone, t.locale);
  };
  const own = props.own.filter(({ zone }) => isInside(zones, zone, view.at));
  // Una publicación puede cambiar de página si entra otra mientras se lee.
  const posts = [...new Map([...own, ...pages.posts].map((post) => [post.id, post])).values()]
    .filter(({ id }) => !social.isRemoved(id))
    .sort((a, b) => b.createdAt - a.createdAt);
  const now = props.now() * 1000;
  const open = (id: string) => {
    opened.current = id;
    props.onOpen(id);
  };

  return (
    <main hidden={!active}>
      <ZoneHeader
        heading={heading}
        zone={nameOf(at.id) ?? at.id}
        scale={scaleOf(at)}
        scales={steps.map(scaleOf)}
        onScaleChange={(scale) => {
          const next = steps.find((zone) => scaleOf(zone) === scale);
          if (next !== undefined) onView({ ...view, at: next.id });
        }}
      >
        <div className="flex flex-wrap items-center gap-x-4 px-4">
          <button
            type="button"
            aria-expanded={searching}
            onClick={() => setSearching(!searching)}
            className="min-h-11 font-medium underline underline-offset-4"
          >
            {t.text("feed.otherZone")}
          </button>
          {ladder(zones, home).some(({ id }) => id === view.base) ? null : (
            <button
              type="button"
              onClick={() => onView({ base: home, at: home })}
              className="min-h-11 font-medium underline underline-offset-4"
            >
              {t.text("feed.myZone")}
            </button>
          )}
        </div>
      </ZoneHeader>
      <div className="mx-auto max-w-150 px-4 pt-2 pb-8">
        {searching ? (
          <section className="flex flex-col gap-4 py-4">
            <ZoneSearch
              catalog={catalog}
              onChoose={({ id }) => {
                setSearching(false);
                onView({ base: id, at: id });
                heading.current?.focus();
              }}
            />
            <Credits credits={catalog.credits} />
          </section>
        ) : null}
        <div className="flex justify-end">
          <Button
            kind="quiet"
            disabled={pages.state === "loading"}
            onClick={() => setRound(round + 1)}
          >
            {t.text("feed.refresh")}
          </Button>
        </div>
        <ul ref={list} aria-label={t.text("feed.posts")}>
          {posts.map((post) => (
            // También cuando se abre con el enlace de la publicación.
            <li key={post.id} onClickCapture={() => (opened.current = post.id)}>
              <Post
                now={now}
                post={{
                  author: social.author(post),
                  text: post.text,
                  lang: post.lang,
                  createdAt: post.createdAt,
                  mode: post.mode,
                  place: post.zone === at.id ? undefined : nameOf(post.zone),
                }}
                media={<Pictures gateway={gateway} cids={post.media} />}
                href={props.threadHref(post.id)}
                counts={social.counts(post.id)}
                liked={social.isLiked(post.id)}
                reposted={social.isReposted(post.id)}
                actions={{
                  onReply: () => {
                    open(post.id);
                  },
                  onLike: () => {
                    social.toggleLike(post.id);
                  },
                  onRepost: () => {
                    social.toggleRepost(post.id);
                  },
                }}
              />
            </li>
          ))}
        </ul>
        <p role="status" className="py-4">
          {pages.state === "loading"
            ? t.text("feed.loading")
            : pages.state === "ready" && posts.length === 0
              ? t.text("feed.empty")
              : null}
        </p>
        <Failure code={pages.code} />
        {pages.state === "failed" ? (
          <Button
            kind="secondary"
            onClick={() => (pages.next === undefined ? setRound(round + 1) : readMore())}
          >
            {t.text("action.retry")}
          </Button>
        ) : pages.state === "ready" && pages.next !== undefined ? (
          <Button kind="secondary" onClick={readMore}>
            {t.text("feed.more")}
          </Button>
        ) : null}
      </div>
    </main>
  );
}
