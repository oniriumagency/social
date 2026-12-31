import type { Zone } from "@social/core/zones";
import { Button, SCALES, useTranslator, ZoneHeader } from "@social/ui";
import { useEffect, useRef, useState, type ReactNode } from "react";

import type { GatewayClient } from "../client.ts";
import { readPost, type FeedPost } from "../posts.ts";
import type { Publisher } from "../publish.ts";
import { isInside, ladder } from "../zone-ladder.ts";
import { Credits, ZoneSearch, type Catalog } from "../zone-picker.tsx";
import { zoneName } from "../zone-search.ts";
import { usePages } from "./pages.ts";
import { HREFS } from "./places.ts";
import { focusPost, PostList } from "./post-list.tsx";
import type { Social } from "./social.tsx";

const PAGE = 20;

/** Qué se lee: `at`, dentro de la escalera de zonas que empieza en `base`. */
export interface View {
  base: string;
  at: string;
}

export function Feed(props: {
  gateway: GatewayClient;
  publisher: Publisher;
  catalog: Catalog;
  home: string;
  view: View;
  onView: (view: View) => void;
  /** Lo que esta persona acaba de publicar: se ve sin esperar a la pasarela. */
  own: readonly FeedPost[];
  social: Social;
  /** Lo que se dice encima de la lista. */
  children?: ReactNode;
  go: (hash: string) => void;
  /** Se está viendo. Al volver de una conversación, la lista sigue donde estaba. */
  active: boolean;
  /** Hora actual, en segundos. */
  now: () => number;
}) {
  const t = useTranslator();
  const { gateway, catalog, home, view, onView, social, active } = props;
  const { zones } = catalog;
  const [searching, setSearching] = useState(false);
  const heading = useRef<HTMLHeadingElement>(null);
  /** La publicación que se abrió: ahí vuelve el foco. */
  const opened = useRef<string>(undefined);
  const list = useRef<HTMLUListElement>(null);
  useEffect(() => {
    if (!active) return;
    // Quien abre la lista por primera vez empieza por el título.
    if (!focusPost(list.current, opened.current)) heading.current?.focus({ preventScroll: true });
    opened.current = undefined;
    // Solo al llegar.
  }, [active]);

  const pages = usePages(
    async (cursor, signal) => {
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
      social.learn(page);
      return { items: posts, next: page.next };
    },
    [gateway, zones, view.at],
  );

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
  const posts = [...new Map([...own, ...pages.items].map((post) => [post.id, post])).values()]
    .filter((post) => social.hiddenAs(post.account) === undefined)
    .sort((a, b) => b.createdAt - a.createdAt);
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
          <a
            href={HREFS.following}
            className="flex min-h-11 items-center font-medium underline underline-offset-4"
          >
            {t.text("following.title")}
          </a>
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
          <Button kind="quiet" disabled={pages.state === "loading"} onClick={pages.refresh}>
            {t.text("feed.refresh")}
          </Button>
        </div>
        {props.children}
        <PostList
          gateway={gateway}
          publisher={props.publisher}
          catalog={catalog}
          social={social}
          entries={posts.map((post) => ({ post }))}
          pages={pages}
          empty={t.text("feed.empty")}
          at={at.id}
          list={list}
          onOpened={(id) => {
            opened.current = id;
          }}
          go={props.go}
          now={props.now()}
        />
      </div>
    </main>
  );
}
