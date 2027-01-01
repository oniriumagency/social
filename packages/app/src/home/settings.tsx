import { Button, useTranslator, type Theme } from "@social/ui";
import { useEffect, useRef, useState } from "react";

import type { GatewayClient } from "../client.ts";
import { readDevices, type Device } from "../devices.ts";
import type { HomeZone, HomeZoneStore } from "../home-zone.ts";
import type { Keyring, KeyringStatus } from "../keyring.ts";
import type { ListStatus } from "../list.ts";
import type { Publisher } from "../publish.ts";
import { Done } from "../welcome/done.tsx";
import { codeOf } from "../welcome/errors.ts";
import {
  Actions,
  Failure,
  Notice,
  PhraseField,
  Step,
  takeField,
  useTask,
} from "../welcome/parts.tsx";
import { ChooseZone } from "../welcome/zone.tsx";
import type { ZoneFinder } from "../zones.ts";
import { accountHref, HREFS } from "./places.ts";
import type { Social } from "./social.tsx";

/** Lo que se puede cambiar de la cuenta en este navegador. */
export function Settings(props: {
  status: ListStatus;
  zone: HomeZone;
  now: number;
  theme: Theme;
  onTheme: (theme: Theme) => void;
  onBack: () => void;
}) {
  const t = useTranslator();
  return (
    <Done {...props} title={t.text("settings.title")}>
      <ul className="flex flex-col border-t-2 border-line">
        {(["zone", "devices", "hidden"] as const).map((screen) => (
          <li key={screen} className="border-b-2 border-line">
            <a
              href={HREFS[screen]}
              className="flex min-h-13 items-center font-bold underline underline-offset-4"
            >
              {t.text(`settings.${screen}`)}
            </a>
          </li>
        ))}
      </ul>
    </Done>
  );
}

/** Cambiar la zona fija, una vez cada 7 días. */
export function ChangeZone(props: {
  finder: ZoneFinder;
  store: HomeZoneStore;
  now: () => number;
  onChanged: () => Promise<void>;
  onBack: () => void;
}) {
  const t = useTranslator();
  const { store, now, onBack } = props;
  const next = store.nextChange(now());
  const title = t.text("settings.zone");
  if (next !== undefined) {
    return (
      <Step title={title} onBack={onBack}>
        <Notice>{t.text("settings.zoneFrom", { when: t.moment(next * 1000) })}</Notice>
      </Step>
    );
  }
  return (
    <ChooseZone
      title={title}
      onBack={onBack}
      zones={props.finder}
      onChosen={async (zone) => {
        store.change(zone, now());
        await props.onChanged();
      }}
    />
  );
}

/** Los navegadores que pueden publicar con esta cuenta, y quitarles el permiso. */
export function Devices(props: {
  account: string;
  gateway: GatewayClient;
  keyring: Keyring;
  publisher: Publisher;
  /** Hora actual, en segundos. */
  now: () => number;
  onBack: () => void;
}) {
  const t = useTranslator();
  const { account, gateway, keyring, publisher, now } = props;
  const [keys, setKeys] = useState<KeyringStatus>();
  const [devices, setDevices] = useState<readonly Device[]>();
  const [code, setCode] = useState<string>();
  const [round, setRound] = useState(0);
  const [asking, setAsking] = useState<string>();
  const [removed, setRemoved] = useState(false);
  const removing = useTask();
  const said = useRef<HTMLParagraphElement>(null);
  useEffect(() => {
    if (removed) said.current?.focus();
  }, [removed]);
  useEffect(() => {
    const stop = new AbortController();
    setCode(undefined);
    Promise.all([keyring.status(), gateway.devices(account, stop.signal)]).then(
      ([status, events]) => {
        if (stop.signal.aborted) return;
        setKeys(status);
        setDevices(readDevices(events, now()));
      },
      (err: unknown) => {
        if (!stop.signal.aborted) setCode(codeOf(err));
      },
    );
    return () => {
      stop.abort();
    };
  }, [account, gateway, keyring, now, round]);

  const others = devices?.filter(({ id }) => id !== keys?.device);
  return (
    <Step title={t.text("settings.devices")} onBack={props.onBack}>
      <p>{t.text("devices.body")}</p>
      <p role="status">
        {devices === undefined && code === undefined ? t.text("feed.loading") : null}
      </p>
      <Failure code={code} />
      {code === undefined ? null : (
        <Button
          kind="secondary"
          onClick={() => {
            setRound(round + 1);
          }}
        >
          {t.text("action.retry")}
        </Button>
      )}
      {removed ? (
        <p ref={said} tabIndex={-1} className="font-bold outline-none">
          {t.text("devices.removed")}
        </p>
      ) : null}
      {others === undefined ? null : others.length === 0 ? (
        <Notice>{t.text("devices.none")}</Notice>
      ) : (
        <ul className="flex flex-col gap-2.5" aria-label={t.text("devices.others")}>
          {others.map((device) => (
            <li key={device.id} className="flex flex-col gap-3 rounded-3xl bg-here px-5 py-4">
              <p className="font-bold wrap-anywhere">
                <bdi>{device.label}</bdi> · {device.id.slice(0, 8)}
              </p>
              <p>
                {t.text("devices.dates", {
                  since: t.moment(device.since * 1000),
                  until: t.moment(device.until * 1000),
                })}
              </p>
              {asking === device.id ? (
                <form
                  className="flex flex-col gap-3"
                  onSubmit={(event) => {
                    event.preventDefault();
                    const phrase =
                      keys?.unlock === "phrase" ? takeField(event, "phrase") : undefined;
                    removing.run(async () => {
                      await publisher.revoke(device, phrase);
                      setDevices((now) => now?.filter(({ id }) => id !== device.id));
                      setAsking(undefined);
                      setRemoved(true);
                    });
                  }}
                >
                  <p>{t.text("devices.confirm")}</p>
                  {keys?.unlock === "phrase" ? (
                    <PhraseField name="phrase" label={t.text("welcome.restore.words")} />
                  ) : null}
                  <Failure
                    code={removing.code}
                    known={{
                      E_ATTESTATION_MISSING: "devices.renewFirst",
                      // El permiso lleva una hora adelantada: solo hay que esperar a que pase.
                      ...(device.grantedAt > now() ? { E_CLOCK_SKEW: "devices.early" } : {}),
                    }}
                  />
                  <Actions>
                    <Button type="submit" disabled={removing.busy}>
                      {t.text(removing.busy ? "devices.removing" : "devices.remove")}
                    </Button>
                    <Button
                      kind="quiet"
                      disabled={removing.busy}
                      onClick={() => {
                        setAsking(undefined);
                      }}
                    >
                      {t.text("action.cancel")}
                    </Button>
                  </Actions>
                </form>
              ) : (
                <Button
                  kind="secondary"
                  aria-label={t.text("devices.removeOne", { code: device.id.slice(0, 8) })}
                  disabled={removing.busy}
                  onClick={() => {
                    removing.clear();
                    setRemoved(false);
                    setAsking(device.id);
                  }}
                >
                  {t.text("devices.remove")}
                </Button>
              )}
            </li>
          ))}
        </ul>
      )}
    </Step>
  );
}

/** A quién se silencia y se bloquea, para dejar de hacerlo. */
export function Hidden(props: { social: Social; onBack: () => void }) {
  const t = useTranslator();
  const { social } = props;
  return (
    <Step title={t.text("settings.hidden")} onBack={props.onBack}>
      <p>{t.text("hidden.body")}</p>
      {social.hidden.length === 0 ? (
        <Notice>{t.text("hidden.none")}</Notice>
      ) : (
        <ul className="flex flex-col" aria-label={t.text("settings.hidden")}>
          {social.hidden.map(({ account, how, name }) => (
            <li
              key={account}
              className="flex flex-wrap items-center gap-x-4 gap-y-2 border-b-2 border-line py-3"
            >
              <div className="min-w-0 flex-1 basis-40">
                <a
                  href={accountHref(account)}
                  className="font-bold wrap-anywhere underline underline-offset-4"
                >
                  <bdi>{name}</bdi>
                </a>
                <p className="text-sm text-muted">
                  {t.text(`hidden.${how}`, { code: account.slice(0, 8) })}
                </p>
              </div>
              <Button
                kind="secondary"
                aria-label={t.text("hidden.showOne", { name })}
                onClick={() => {
                  social.hide(account, undefined);
                }}
              >
                {t.text("hidden.show")}
              </Button>
            </li>
          ))}
        </ul>
      )}
    </Step>
  );
}
