import { Button, useTranslator } from "@social/ui";
import { useEffect, useRef, useState, type ReactNode, type RefObject } from "react";

import type { GatewayClient } from "../client.ts";
import type { Keyring, KeyringStatus } from "../keyring.ts";
import type { Moderator } from "../moderator.ts";
import { Failure, Notice, useTask } from "../welcome/parts.tsx";
import { DEVICE_LABEL } from "../welcome/services.ts";
import { InForceList } from "./in-force.tsx";
import { Queue } from "./queue.tsx";
import { SignForm } from "./sign.tsx";

/** Con cuánto se avisa de que el permiso de este navegador se acaba, en segundos. */
const RENEW_BEFORE = 10 * 24 * 60 * 60;

/** La pasarela no reconoce a esta cuenta como de quien modera. */
const STRANGER = ["E_AUTH_INVALID", "E_ATTESTATION_MISSING", "E_LEVEL_INSUFFICIENT"];

/** Lo que comparten las dos listas. */
export interface Desk {
  gateway: GatewayClient;
  moderator: Moderator;
  /** Cómo se abre la llave de quien modera. */
  unlock: KeyringStatus["unlock"];
  now: () => number;
  /** Algo cambió: se dice, y el foco va a donde se dice. */
  onDone: (said: string) => void;
  /** Con qué se dice que una lista no cargó. */
  failed: (code: string | undefined) => ReactNode;
}

const TABS = ["reports", "inForce"] as const;

/** El panel de quien modera. */
export function Panel(props: {
  gateway: GatewayClient;
  keyring: Keyring;
  keys: KeyringStatus;
  moderator: Moderator;
  now: () => number;
  onRenewed: () => Promise<void>;
}) {
  const t = useTranslator();
  const { gateway, keyring, keys, moderator, now } = props;
  const [tab, setTab] = useState<(typeof TABS)[number]>("reports");
  const [said, setSaid] = useState<{ text: string }>();
  const status = useRef<HTMLParagraphElement>(null);
  const renewing = useTask();
  useEffect(() => {
    if (said !== undefined) status.current?.focus();
  }, [said]);

  const desk: Desk = {
    gateway,
    moderator,
    unlock: keys.unlock,
    now,
    onDone: (text) => {
      setSaid({ text });
    },
    failed: (code) =>
      code !== undefined && STRANGER.includes(code) ? (
        <Notice>{t.text("moderation.stranger")}</Notice>
      ) : (
        <Failure code={code} />
      ),
  };
  return (
    <main className="mx-auto flex max-w-150 flex-col gap-5 px-4 py-8">
      <h1 className="text-2xl font-bold">{t.text("moderation.title")}</h1>
      <nav aria-label={t.text("moderation.title")} className="flex gap-2.5 border-b-2 border-line">
        {TABS.map((name) => (
          <button
            key={name}
            type="button"
            aria-pressed={tab === name}
            onClick={() => {
              setSaid(undefined);
              setTab(name);
            }}
            className="-mb-0.5 min-h-11 border-b-4 border-transparent px-2 font-medium aria-pressed:border-ink aria-pressed:font-bold"
          >
            {t.text(`moderation.${name}`)}
          </button>
        ))}
      </nav>
      <Said text={said?.text} at={status} />
      {keys.grantExpiresAt - now() > RENEW_BEFORE ? null : (
        <section className="flex flex-col gap-3 rounded-3xl border-2 border-ink px-5 py-4">
          <p>{t.text("moderation.renew", { when: t.moment(keys.grantExpiresAt * 1000) })}</p>
          <SignForm
            task={renewing}
            unlock={keys.unlock}
            action={t.text("moderation.renewNow")}
            onSign={(phrase) => {
              renewing.run(async () => {
                await keyring.renew(DEVICE_LABEL, phrase);
                await props.onRenewed();
              });
            }}
          />
        </section>
      )}
      {/* Con un permiso nuevo se vuelve a leer. */}
      {tab === "reports" ? (
        <Queue key={keys.grant} desk={desk} />
      ) : (
        <InForceList key={keys.grant} desk={desk} />
      )}
      <Code account={keys.account} />
    </main>
  );
}

function Said(props: { text: string | undefined; at: RefObject<HTMLParagraphElement | null> }) {
  return (
    <p ref={props.at} tabIndex={-1} role="status" className="font-bold outline-none empty:hidden">
      {props.text}
    </p>
  );
}

/** El código público que hay que darle a quien administra el servidor. */
function Code({ account }: { account: string }) {
  const t = useTranslator();
  const [copied, setCopied] = useState(false);
  return (
    <section className="flex flex-col items-start gap-2 border-t-2 border-line pt-5 text-sm">
      <h2 className="font-bold">{t.text("moderation.code")}</h2>
      <p className="font-mono wrap-anywhere">{account}</p>
      <p className="text-muted">{t.text("moderation.codeHint")}</p>
      <Button
        kind="secondary"
        onClick={() => {
          navigator.clipboard.writeText(account).then(
            () => {
              setCopied(true);
            },
            // Sin permiso para copiar, el código sigue a la vista.
            () => undefined,
          );
        }}
      >
        {t.text(copied ? "moderation.copied" : "moderation.copy")}
      </Button>
    </section>
  );
}
