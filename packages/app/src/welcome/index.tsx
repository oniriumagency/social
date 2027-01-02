import type { Theme } from "@social/ui";
import { useTranslator } from "@social/ui";
import { useCallback, useEffect, useState, type ReactNode } from "react";

import type { HomeZone } from "../home-zone.ts";
import type { KeyringStatus, PendingAccount } from "../keyring.ts";
import type { ListStatus } from "../list.ts";
import { Done } from "./done.tsx";
import { codeOf } from "./errors.ts";
import { Finish } from "./finish.tsx";
import { Invite } from "./invite.tsx";
import { Failure, Step, useTask } from "./parts.tsx";
import { Protect } from "./protect.tsx";
import type { WelcomeServices } from "./services.ts";
import { Start } from "./start.tsx";
import { Restore, Words } from "./words.tsx";
import { ChooseZone } from "./zone.tsx";

export type { WelcomeServices } from "./services.ts";

/** Lo que hay guardado en este navegador. De aquí sale en qué pantalla va cada persona. */
interface Saved {
  keys: KeyringStatus | undefined;
  enrolled: boolean;
  listing: ListStatus | undefined;
  zone: HomeZone | undefined;
}

async function read(services: WelcomeServices): Promise<Saved> {
  const [keys, enrollment, listing] = await Promise.all([
    services.keyring.status(),
    services.invitations.enrollment(),
    services.membership.status(),
  ]);
  return { keys, enrolled: enrollment !== "none", listing, zone: services.homeZone.load() };
}

/**
 * La bienvenida: invitación, 24 palabras, huella, zona y alta. Se puede cerrar la página en
 * cualquier momento desde que la cuenta está guardada: al volver, sigue donde iba.
 */
export function Welcome(props: {
  services: WelcomeServices;
  theme: Theme;
  onTheme: (theme: Theme) => void;
  /** Hora actual, en segundos. */
  now?: () => number;
  /** Lo que se abre con la cuenta lista. Sin ello, se dice que está creada. */
  home?: (ready: {
    account: string;
    status: ListStatus;
    zone: HomeZone;
    /** Lee otra vez lo guardado, por ejemplo al cambiar de zona. */
    reload: () => Promise<void>;
  }) => ReactNode;
}) {
  const { services } = props;
  const now = (props.now ?? (() => Math.floor(Date.now() / 1000)))();
  const task = useTask();
  const [saved, setSaved] = useState<Saved>();
  const [readCode, setReadCode] = useState<string>();
  const [code, setCode] = useState("");
  const [restoring, setRestoring] = useState(false);
  const [account, setAccount] = useState<PendingAccount>();
  const [confirmed, setConfirmed] = useState(false);
  /** Acaba de terminar: antes de entrar, se le dice. */
  const [justCreated, setJustCreated] = useState(false);
  const [joinedElsewhere, setJoinedElsewhere] = useState(false);

  const reload = useCallback(async () => {
    setSaved(await read(services));
  }, [services]);
  useEffect(() => {
    reload().catch((err: unknown) => {
      setReadCode(codeOf(err));
    });
  }, [reload]);

  if (readCode !== undefined) return <Broken code={readCode} />;
  if (saved === undefined) return null;
  const { keys, enrolled, listing, zone } = saved;

  if (keys === undefined) {
    if (account !== undefined) {
      return confirmed ? (
        <Protect account={account} onDone={reload} />
      ) : (
        <Words account={account} onDone={() => setConfirmed(true)} />
      );
    }
    const failure = <Failure code={task.code} />;
    if (restoring) {
      return (
        <Restore
          task={task}
          failure={failure}
          onPhrase={(phrase) =>
            task.run(async () => {
              const restored = await services.keyring.restore(phrase);
              setConfirmed(true);
              setAccount(restored);
            })
          }
          onBack={() => {
            task.clear();
            setRestoring(false);
          }}
        />
      );
    }
    return (
      <Start
        busy={task.busy}
        failure={failure}
        onCreate={(typed) =>
          task.run(async () => {
            setCode(typed);
            setAccount(await services.keyring.create());
          })
        }
        onRestore={() => {
          task.clear();
          setRestoring(true);
        }}
      />
    );
  }

  const needsPhrase = keys.unlock === "phrase";
  if (listing === undefined && !enrolled && !joinedElsewhere) {
    return (
      <Invite
        invitations={services.invitations}
        code={code}
        needsPhrase={needsPhrase}
        onDone={reload}
        onAlready={() => setJoinedElsewhere(true)}
      />
    );
  }
  if (zone === undefined) {
    return (
      <ChooseZone
        zones={services.zones}
        onChosen={async (chosen) => {
          services.homeZone.save(chosen);
          await reload();
        }}
      />
    );
  }
  if (listing === undefined || now >= listing.renewAt) {
    return (
      <Finish
        services={services}
        needsPhrase={needsPhrase}
        renewing={listing !== undefined}
        onDone={async () => {
          if (listing === undefined) setJustCreated(true);
          await reload();
        }}
        onInvite={joinedElsewhere ? () => setJoinedElsewhere(false) : undefined}
      />
    );
  }
  if (props.home !== undefined && !justCreated) {
    return props.home({ account: keys.account, status: listing, zone, reload });
  }
  return (
    <Done
      status={listing}
      zone={zone}
      now={now}
      theme={props.theme}
      onTheme={props.onTheme}
      onEnter={props.home && (() => setJustCreated(false))}
    />
  );
}

/** El navegador no deja ni leer lo guardado. */
function Broken(props: { code: string }) {
  const t = useTranslator();
  return (
    <Step title={t.text("welcome.start.title")}>
      <Failure code={props.code} />
    </Step>
  );
}

/** Lo que se ve en una dirección que no existe. */
export function NotFound() {
  const t = useTranslator();
  return (
    <Step title={t.text("notFound.title")}>
      <p>{t.text("notFound.body")}</p>
      <a href="/">{t.text("notFound.home")}</a>
    </Step>
  );
}

/** Lo que se ve cuando esta versión no trae las llaves de ninguna red. */
export function Closed() {
  const t = useTranslator();
  return (
    <Step title={t.text("welcome.closed.title")}>
      <p>{t.text("welcome.closed.body")}</p>
    </Step>
  );
}
