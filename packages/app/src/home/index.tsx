import { Button, NavBar, useTranslator, type Section, type Theme } from "@social/ui";
import { useEffect, useMemo, useState } from "react";

import type { GatewayClient } from "../client.ts";
import type { HomeZone } from "../home-zone.ts";
import type { Keyring } from "../keyring.ts";
import type { ListStatus } from "../list.ts";
import type { FeedPost } from "../posts.ts";
import { createPublisher } from "../publish.ts";
import { Done } from "../welcome/done.tsx";
import { codeOf } from "../welcome/errors.ts";
import { Failure } from "../welcome/parts.tsx";
import { firstOpen, isInside } from "../zone-ladder.ts";
import { useCatalog } from "../zone-picker.tsx";
import type { ZoneFinder } from "../zones.ts";
import { Compose, EMPTY_DRAFT, type Draft } from "./compose.tsx";
import { Feed, type View } from "./feed.tsx";

/** Lo que usa el inicio, además de la cuenta que deja lista la bienvenida. */
export interface HomeServices {
  keyring: Keyring;
  gateway: GatewayClient;
  zones: ZoneFinder;
}

/** Las direcciones de cada pantalla. Van tras `#`: el servidor no las ve. */
const HREFS = { home: "#inicio", post: "#publicar", profile: "#cuenta" } as const;
type Place = keyof typeof HREFS;

function currentPlace(): Place {
  const { hash } = window.location;
  return hash === HREFS.post ? "post" : hash === HREFS.profile ? "profile" : "home";
}

function usePlace(): [Place, (place: Place) => void] {
  const [place, setPlace] = useState(currentPlace);
  useEffect(() => {
    const changed = () => {
      setPlace(currentPlace());
      window.scrollTo(0, 0);
    };
    window.addEventListener("hashchange", changed);
    return () => {
      window.removeEventListener("hashchange", changed);
    };
  }, []);
  return [
    place,
    (next) => {
      window.location.hash = HREFS[next];
    },
  ];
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
  const [place, go] = usePlace();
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
    screen = (
      <Feed
        gateway={gateway}
        catalog={catalog}
        account={account}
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
  }

  const section: Partial<Record<Place, Section>> = { home: "home", profile: "profile" };
  return (
    <div className="flex min-h-dvh flex-col">
      <div className="flex-1">{screen}</div>
      <p role="status" className="sr-only">
        {published && place === "home" ? t.text("compose.done") : null}
      </p>
      <div className="sticky bottom-0 z-10">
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
