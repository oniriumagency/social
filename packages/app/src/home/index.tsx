import { Button, IconButton, NavBar, useTranslator, type Section, type Theme } from "@social/ui";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";

import type { GatewayClient } from "../client.ts";
import type { HomeZone } from "../home-zone.ts";
import type { Keyring } from "../keyring.ts";
import type { ListStatus } from "../list.ts";
import type { FeedPost } from "../posts.ts";
import { createPublisher } from "../publish.ts";
import { Done } from "../welcome/done.tsx";
import { codeOf } from "../welcome/errors.ts";
import { Failure } from "../welcome/parts.tsx";
import { firstOpen, isInside, PRECISION } from "../zone-ladder.ts";
import { useCatalog } from "../zone-picker.tsx";
import type { ZoneFinder } from "../zones.ts";
import { Compose, EMPTY_DRAFT, type Draft } from "./compose.tsx";
import { Feed, type View } from "./feed.tsx";
import { useSocial } from "./social.tsx";
import { Thread } from "./thread.tsx";

/** Lo que usa el inicio, además de la cuenta que deja lista la bienvenida. */
export interface HomeServices {
  keyring: Keyring;
  gateway: GatewayClient;
  zones: ZoneFinder;
}

/** Las direcciones de cada pantalla. Van tras `#`: el servidor no las ve. */
const HREFS = { home: "#inicio", post: "#publicar", profile: "#cuenta" } as const;
type Place = keyof typeof HREFS | "thread";
const THREAD = "#p/";
const threadHref = (id: string) => `${THREAD}${id}`;

/** Lo que dice la dirección. */
function readPlace(hash: string): { place: Place; thread?: string } {
  const thread = hash.startsWith(THREAD) ? hash.slice(THREAD.length) : "";
  if (/^[0-9a-f]{64}$/.test(thread)) return { place: "thread", thread };
  if (hash === HREFS.post) return { place: "post" };
  return { place: hash === HREFS.profile ? "profile" : "home" };
}

/** Dónde se está. Al volver de una conversación, la lista sigue a la misma altura. */
function usePlace() {
  const [hash, setHash] = useState(() => window.location.hash);
  const here = readPlace(hash);
  const { place } = here;
  const height = useRef(0);
  const before = useRef(place);
  useEffect(() => {
    const changed = () => {
      setHash(window.location.hash);
    };
    // El navegador cambiaría la altura antes de que la lista vuelva a estar.
    window.history.scrollRestoration = "manual";
    window.addEventListener("hashchange", changed);
    return () => {
      window.removeEventListener("hashchange", changed);
    };
  }, []);
  useEffect(() => {
    if (place !== "home") return;
    const moved = () => {
      height.current = window.scrollY;
    };
    window.addEventListener("scroll", moved, { passive: true });
    return () => {
      window.removeEventListener("scroll", moved);
    };
  }, [place]);
  useLayoutEffect(() => {
    const back = before.current === "thread" && place === "home";
    before.current = place;
    window.scrollTo(0, back ? height.current : 0);
    if (!back && place === "home") height.current = 0;
  }, [hash, place]);
  return here;
}

function go(place: keyof typeof HREFS) {
  window.location.hash = HREFS[place];
}

const nowInSeconds = () => Math.floor(Date.now() / 1000);

/** Leer y publicar. */
export function Home(props: {
  services: HomeServices;
  account: string;
  status: ListStatus;
  zone: HomeZone;
  theme: Theme;
  onTheme: (theme: Theme) => void;
  /** Hora actual, en segundos. */
  now?: (() => number) | undefined;
}) {
  const t = useTranslator();
  const { account, status, zone } = props;
  const { gateway, keyring, zones: finder } = props.services;
  const now = props.now ?? nowInSeconds;
  const publisher = useMemo(
    () => createPublisher({ gateway, keyring, now }),
    [gateway, keyring, now],
  );
  const catalog = useCatalog(finder);
  const { zones } = catalog;
  const [open, setOpen] = useState<ReadonlySet<string>>();
  const [openCode, setOpenCode] = useState<string>();
  const [attempt, setAttempt] = useState(0);
  const { place, thread } = usePlace();
  const social = useSocial({ gateway, publisher, account, active: status.validFrom <= now() });
  /** Lo que se está escribiendo en cada conversación. */
  const [replies, setReplies] = useState<Readonly<Record<string, string>>>({});
  const [view, setView] = useState<View>();
  const [draft, setDraft] = useState<Draft>(EMPTY_DRAFT);
  const [own, setOwn] = useState<readonly FeedPost[]>([]);
  const [published, setPublished] = useState(false);

  useEffect(() => {
    const stop = new AbortController();
    gateway.openZones(stop.signal).then(
      (ids) => {
        setOpen(new Set(ids));
      },
      (err: unknown) => {
        if (!stop.signal.aborted) setOpenCode(codeOf(err));
      },
    );
    return () => {
      stop.abort();
    };
  }, [gateway, attempt]);

  // Con un mapa nuevo, su zona puede ya no existir.
  const home = (zones.find(({ id }) => id === zone.id) ?? zones.find(({ level }) => level === 0))
    ?.id;
  // Se empieza donde se publica: en una zona cerrada no habría nada que leer.
  const start = open && home && firstOpen(zones, home, open)?.id;
  const reading =
    view ?? (home === undefined || start === undefined ? undefined : { base: home, at: start });
  const failed = openCode ?? catalog.code;

  let screen;
  if (place === "profile") {
    screen = (
      <Done
        title={t.text("nav.profile")}
        status={status}
        zone={zone}
        now={now()}
        theme={props.theme}
        onTheme={props.onTheme}
      />
    );
  } else if (open === undefined || home === undefined || reading === undefined) {
    screen = (
      <main className="mx-auto flex max-w-130 flex-col gap-5 px-5 py-10">
        <h1 className="sr-only">{t.text("nav.home")}</h1>
        <p role="status">{failed === undefined ? t.text("feed.loading") : null}</p>
        <Failure code={failed} />
        {failed === undefined ? null : (
          <Button
            onClick={() => {
              setOpenCode(undefined);
              setAttempt(attempt + 1);
              catalog.retry();
            }}
          >
            {t.text("action.retry")}
          </Button>
        )}
      </main>
    );
  } else if (place === "post") {
    screen = (
      <Compose
        publisher={publisher}
        finder={finder}
        catalog={catalog}
        open={open}
        status={status}
        home={home}
        draft={draft}
        onDraft={setDraft}
        now={now}
        onDone={(post) => {
          setOwn([post, ...own]);
          setDraft(EMPTY_DRAFT);
          setPublished(true);
          // Que se vea lo que se acaba de publicar.
          if (!isInside(zones, post.zone, reading.at)) setView({ base: post.zone, at: post.zone });
          go("home");
        }}
      />
    );
  } else {
    screen = null;
  }
  // La lista sigue ahí debajo de una conversación: al volver no se carga otra vez.
  let feed = null;
  const listed = place === "home" || place === "thread";
  if (listed && open !== undefined && home !== undefined && reading !== undefined) {
    feed = (
      <Feed
        gateway={gateway}
        catalog={catalog}
        social={social}
        threadHref={threadHref}
        onOpen={(id) => {
          window.location.hash = threadHref(id);
        }}
        active={place === "home"}
        home={home}
        view={reading}
        onView={(next) => {
          setPublished(false);
          setView(next);
        }}
        own={own}
        now={now}
      />
    );
    if (thread !== undefined) {
      screen = (
        <Thread
          key={thread}
          id={thread}
          gateway={gateway}
          publisher={publisher}
          catalog={catalog}
          social={social}
          account={account}
          status={status}
          zone={firstOpen(zones, home, open, PRECISION)?.id ?? home}
          draft={replies[thread] ?? ""}
          onDraft={(text) => {
            setReplies((old) => ({ ...old, [thread]: text }));
          }}
          onBack={() => {
            go("home");
          }}
          now={now}
        />
      );
    }
  }

  const section: Partial<Record<Place, Section>> = { home: "home", profile: "profile" };
  return (
    <div className="flex min-h-dvh flex-col">
      <div className="flex-1">
        {feed}
        {screen}
      </div>
      <p role="status" className="sr-only">
        {published && place === "home" ? t.text("compose.done") : null}
      </p>
      <div className="sticky bottom-0 z-10">
        {social.code === undefined ? null : (
          <div className="mx-auto flex max-w-150 items-center gap-1 bg-ground px-4 py-2">
            <div className="flex-1">
              <Failure code={social.code} />
            </div>
            <IconButton icon="close" label={t.text("action.close")} onClick={social.clear} />
          </div>
        )}
        <NavBar
          current={section[place]}
          hrefs={{ home: HREFS.home, profile: HREFS.profile }}
          onPost={() => {
            setPublished(false);
            go("post");
          }}
        />
      </div>
    </div>
  );
}
