import { useEffect, useRef, type ReactNode, type RefObject } from "react";

import type { FeedOptions, GatewayClient, TimelinePage } from "../client.ts";
import { readPost } from "../posts.ts";
import type { Publisher } from "../publish.ts";
import type { Catalog } from "../zone-picker.tsx";
import { usePages, type Pages } from "./pages.ts";
import { focusPost, PostList, type Entry } from "./post-list.tsx";
import type { Social } from "./social.tsx";

const PAGE = 20;

/** Lo que se había leído de cada lista, para encontrarla igual al volver. */
export type Kept = Map<string, { pages: Pages<Entry>; opened: string | undefined }>;

/** Lo que hace falta para enseñar publicaciones en cualquier pantalla. */
export interface Reading {
  gateway: GatewayClient;
  publisher: Publisher;
  catalog: Catalog;
  social: Social;
  kept: Kept;
  /** Dónde se está: es el nombre de la lista en `kept`. */
  hash: string;
  isBack: boolean;
  go: (hash: string) => void;
  /** Hora actual, en segundos. */
  now: () => number;
}

/** Lo que publican y republican unas cuentas. */
export function Timeline(props: {
  reading: Reading;
  read: (options: FeedOptions, signal: AbortSignal) => Promise<TimelinePage>;
  /** De quién puede ser lo que llega (I-9). */
  isFrom: (account: string) => boolean;
  empty: ReactNode;
  /** La cuenta de este perfil: aunque esté silenciada, aquí se lee. */
  about?: string;
  heading: RefObject<HTMLHeadingElement | null>;
}) {
  const { kept, hash, isBack, social, ...rest } = props.reading;
  const before = useRef(isBack ? kept.get(hash) : undefined);
  const opened = useRef(before.current?.opened);
  const list = useRef<HTMLUListElement>(null);
  const pages = usePages<Entry>(
    async (cursor, signal) => {
      const page = await props.read(
        { limit: PAGE, ...(cursor === undefined ? {} : { cursor }) },
        signal,
      );
      social.learn(page);
      return { items: toEntries(page, props.isFrom), next: page.next };
    },
    [],
    before.current?.pages,
  );
  const { items, next, state, code } = pages;

  useEffect(() => {
    // Lo que no llegó a leerse se pide otra vez al volver.
    if (state === "ready")
      kept.set(hash, { pages: { items, next, state, code }, opened: undefined });
  }, [kept, hash, items, next, state, code]);
  const { heading } = props;
  useEffect(() => {
    if (!focusPost(list.current, opened.current)) heading.current?.focus({ preventScroll: true });
    // Solo al llegar.
  }, [heading]);

  // Varias personas pueden republicar lo mismo: basta con la más reciente.
  const isHidden = (who: string) => who !== props.about && social.hiddenAs(who) !== undefined;
  // Lo de quien no se quiere ver se quita antes: puede haberlo republicado también otra persona.
  const seen = items.filter(
    ({ post, by }) => !isHidden(post.account) && (by === undefined || !isHidden(by)),
  );
  const entries = seen.filter(
    ({ post }, at) => seen.findIndex((other) => other.post.id === post.id) === at,
  );
  return (
    <PostList
      {...rest}
      social={social}
      entries={entries}
      pages={pages}
      empty={props.empty}
      list={list}
      onOpened={(id) => {
        const mine = kept.get(hash);
        if (mine !== undefined) mine.opened = id;
      }}
      now={props.reading.now()}
    />
  );
}

/** Junta cada republicación con lo que cita. Lo que no es de quien se pidió no sale. */
export function toEntries(page: TimelinePage, isFrom: (account: string) => boolean): Entry[] {
  const cited = new Map(page.reposted.map((event) => [event.id, readPost(event)]));
  return page.events.flatMap((event) => {
    if (!isFrom(event.account)) return [];
    if (event.kind === "post.create") {
      const post = readPost(event);
      return post === undefined || post.reply !== undefined ? [] : [{ post }];
    }
    const { target } = event.content;
    const post = typeof target === "string" ? cited.get(target) : undefined;
    return post === undefined ? [] : [{ post, by: event.account }];
  });
}
