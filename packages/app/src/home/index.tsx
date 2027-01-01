import { Button, IconButton, NavBar, useTranslator, type Section, type Theme } from "@social/ui";
import { useEffect, useMemo, useRef, useState } from "react";

import type { GatewayClient } from "../client.ts";
import type { HiddenStore } from "../hidden.ts";
import type { HomeZone, HomeZoneStore } from "../home-zone.ts";
import type { Keyring } from "../keyring.ts";
import type { ListStatus } from "../list.ts";
import type { FeedPost } from "../posts.ts";
import { createPublisher } from "../publish.ts";
import { codeOf } from "../welcome/errors.ts";
import { Failure } from "../welcome/parts.tsx";
import { firstOpen, isInside, PRECISION } from "../zone-ladder.ts";
import { useCatalog } from "../zone-picker.tsx";
import type { ZoneFinder } from "../zones.ts";
import { Compose, EMPTY_DRAFT, type Draft } from "./compose.tsx";
import { Feed, type View } from "./feed.tsx";
import { Following } from "./following.tsx";
import { Inviter, type InviterMemory } from "./inviter.tsx";
import { HREFS, usePlaces, type Screen } from "./places.ts";
import { EditProfile, Profile } from "./profile.tsx";
import { ChangeZone, Devices, Hidden, Settings } from "./settings.tsx";
import { useSocial } from "./social.tsx";
import { Thread, type KeptThreads } from "./thread.tsx";
import type { Kept, Reading } from "./timeline.tsx";

/** Lo que usa el inicio, además de la cuenta que deja lista la bienvenida. */
export interface HomeServices {
  keyring: Keyring;
  gateway: GatewayClient;
  zones: ZoneFinder;
  homeZone: HomeZoneStore;
  hidden: HiddenStore;
  invitations: InviterMemory;
}

const nowInSeconds = () => Math.floor(Date.now() / 1000);

/** Leer y publicar. */
export function Home(props: {
  services: HomeServices;
  account: string;
  status: ListStatus;
  zone: HomeZone;
  /** Lee otra vez la zona guardada. */
  reload: () => Promise<void>;
  theme: Theme;
  onTheme: (theme: Theme) => void;
  /** Hora actual, en segundos. */
  now?: (() => number) | undefined;
}) {
  const t = useTranslator();
  const { account, status, zone } = props;
  const { gateway, keyring, zones: finder, homeZone, hidden, invitations } = props.services;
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
  const places = usePlaces();
  const { place, go, back } = places;
  /** Lo leído en cada pantalla, para encontrarlo igual al volver atrás. */
  const [kept] = useState<Kept>(() => new Map());
  const [keptThreads] = useState<KeptThreads>(() => new Map());
  /** El feed sigue ahí debajo de las demás pantallas. Se lee de nuevo si se llega de nuevo. */
  const [feedStep, setFeedStep] = useState<number>();
  const isNewFeed = feedStep === undefined || (!places.isBack && feedStep !== places.step);
  if (place.screen === "home" && isNewFeed) setFeedStep(places.step);
  const active = status.validFrom <= now();
  const social = useSocial({ gateway, publisher, account, hidden, active });
  const { dismiss } = social;
  useEffect(() => dismiss, [dismiss, places.step]);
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

  const timeline: Reading = {
    gateway,
    publisher,
    catalog,
    social,
    kept,
    hash: places.hash,
    isBack: places.isBack,
    go,
    now,
  };
  let screen;
  const profile =
    place.screen === "account" ? place.id : place.screen === "profile" ? account : undefined;
  if (profile !== undefined) {
    screen = (
      <Profile
        key={places.hash}
        account={profile}
        reading={timeline}
        status={status}
        onBack={back}
      />
    );
  } else if (place.screen === "edit") {
    screen = (
      <EditProfile
        account={account}
        gateway={gateway}
        publisher={publisher}
        social={social}
        status={status}
        now={now}
        onDone={back}
      />
    );
  } else if (place.screen === "following") {
    screen = <Following reading={timeline} publisher={publisher} status={status} onBack={back} />;
  } else if (place.screen === "settings") {
    screen = (
      <Settings
        onBack={back}
        status={status}
        zone={zone}
        now={now()}
        theme={props.theme}
        onTheme={props.onTheme}
      />
    );
  } else if (place.screen === "zone") {
    screen = (
      <ChangeZone
        finder={finder}
        store={homeZone}
        now={now}
        onBack={back}
        onChanged={async () => {
          await props.reload();
          setView(undefined);
          back();
        }}
      />
    );
  } else if (place.screen === "devices") {
    screen = <Devices {...{ account, gateway, keyring, publisher, now }} onBack={back} />;
  } else if (place.screen === "hidden") {
    screen = <Hidden social={social} onBack={back} />;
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
  } else if (place.screen === "post") {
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
          go(HREFS.home);
        }}
      />
    );
  } else if (place.screen === "thread") {
    const { id } = place;
    screen = (
      <Thread
        key={id}
        id={id}
        gateway={gateway}
        publisher={publisher}
        catalog={catalog}
        social={social}
        account={account}
        status={status}
        zone={firstOpen(zones, home, open, PRECISION)?.id ?? home}
        draft={replies[id] ?? ""}
        onDraft={(text) => {
          setReplies((old) => ({ ...old, [id]: text }));
        }}
        onBack={back}
        kept={keptThreads}
        isBack={places.isBack}
        now={now}
      />
    );
  } else {
    screen = null;
  }
  let feed = null;
  if (feedStep !== undefined && home !== undefined && reading !== undefined) {
    feed = (
      <Feed
        key={feedStep}
        gateway={gateway}
        publisher={publisher}
        catalog={catalog}
        social={social}
        go={go}
        active={place.screen === "home"}
        home={home}
        view={reading}
        onView={(next) => {
          setPublished(false);
          setView(next);
        }}
        own={own}
        now={now}
      >
        {active ? <Inviter memory={invitations} social={social} /> : null}
      </Feed>
    );
  }

  const section: Partial<Record<Screen | "thread" | "account", Section>> = {
    home: "home",
    profile: "profile",
    edit: "profile",
    settings: "profile",
    zone: "profile",
    devices: "profile",
    hidden: "profile",
  };
  return (
    <div className="flex min-h-dvh flex-col">
      <div className="flex-1">
        {feed}
        {screen}
      </div>
      <p role="status" className="sr-only">
        {published && place.screen === "home" ? t.text("compose.done") : null}
      </p>
      <div className="sticky bottom-0 z-10">
        {social.notice === undefined ? null : (
          <Said key={social.notice.text} {...social.notice} onClose={dismiss} />
        )}
        {social.code === undefined ? null : (
          <div className="mx-auto flex max-w-150 items-center gap-1 bg-ground px-4 py-2">
            <div className="flex-1">
              <Failure code={social.code} />
            </div>
            <IconButton icon="close" label={t.text("action.close")} onClick={social.clear} />
          </div>
        )}
        <NavBar
          current={section[place.screen]}
          hrefs={{ home: HREFS.home, profile: HREFS.profile }}
          onPost={() => {
            setPublished(false);
            go(HREFS.post);
          }}
        />
      </div>
    </div>
  );
}

/** Lo que se acaba de hacer. El foco viene aquí: lo que se tocó puede haber desaparecido. */
function Said(props: { text: string; undo: () => void; onClose: () => void }) {
  const t = useTranslator();
  const text = useRef<HTMLParagraphElement>(null);
  useEffect(() => {
    text.current?.focus();
  }, []);
  return (
    <section
      aria-labelledby="said"
      className="mx-auto flex max-w-150 items-center gap-1 border-t border-line bg-ground px-4 py-2"
    >
      <p id="said" ref={text} tabIndex={-1} className="flex-1 font-bold wrap-anywhere outline-none">
        {props.text}
      </p>
      <Button kind="quiet" onClick={props.undo}>
        {t.text("action.undo")}
      </Button>
      <IconButton icon="close" label={t.text("action.close")} onClick={props.onClose} />
    </section>
  );
}
