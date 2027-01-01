import { Button, useTranslator } from "@social/ui";
import { useCallback, useEffect, useMemo, useState } from "react";

import type { GatewayClient } from "../client.ts";
import type { Keyring, KeyringStatus, PendingAccount } from "../keyring.ts";
import { createModerator } from "../moderator.ts";
import { codeOf } from "../welcome/errors.ts";
import { Actions, Failure, Notice, Step, useTask } from "../welcome/parts.tsx";
import { Protect } from "../welcome/protect.tsx";
import { Restore, Words } from "../welcome/words.tsx";
import { Panel } from "./panel.tsx";

export interface ModerationServices {
  gateway: GatewayClient;
  /** Las llaves de quien modera. No son las de su cuenta personal (ADR-060). */
  keyring: Keyring;
}

/** La entrada de quien modera: crear o recuperar su cuenta aparte, y el panel. */
export function Moderation(props: {
  services: ModerationServices;
  /** Hora actual, en segundos. */
  now?: () => number;
}) {
  const { gateway, keyring } = props.services;
  const now = useMemo(() => props.now ?? (() => Math.floor(Date.now() / 1000)), [props.now]);
  const moderator = useMemo(
    () => createModerator({ gateway, keyring, now }),
    [gateway, keyring, now],
  );
  const [saved, setSaved] = useState<{ keys: KeyringStatus | undefined }>();
  const [code, setCode] = useState<string>();
  const reload = useCallback(async () => {
    setSaved({ keys: await keyring.status() });
  }, [keyring]);
  useEffect(() => {
    reload().catch((err: unknown) => {
      setCode(codeOf(err));
    });
  }, [reload]);

  if (code !== undefined) return <Broken code={code} />;
  if (saved === undefined) return null;
  if (saved.keys === undefined) return <Enter keyring={keyring} onDone={reload} />;
  return (
    <Panel
      gateway={gateway}
      keyring={keyring}
      keys={saved.keys}
      moderator={moderator}
      now={now}
      onRenewed={reload}
    />
  );
}

/** El navegador no deja ni leer lo guardado. */
function Broken(props: { code: string }) {
  const t = useTranslator();
  return (
    <Step title={t.text("moderation.start.title")}>
      <Failure code={props.code} />
    </Step>
  );
}

function Enter(props: { keyring: Keyring; onDone: () => Promise<void> }) {
  const t = useTranslator();
  const { keyring, onDone } = props;
  const task = useTask();
  const [restoring, setRestoring] = useState(false);
  const [account, setAccount] = useState<PendingAccount>();
  const [confirmed, setConfirmed] = useState(false);

  if (account !== undefined) {
    return confirmed ? (
      <Protect
        account={account}
        onDone={onDone}
        texts={{ body: "moderation.protect.body", withoutHint: "moderation.protect.without" }}
      />
    ) : (
      <Words
        account={account}
        onDone={() => {
          setConfirmed(true);
        }}
      />
    );
  }
  const failure = <Failure code={task.code} />;
  if (restoring) {
    return (
      <Restore
        task={task}
        failure={failure}
        onPhrase={(phrase) => {
          task.run(async () => {
            const restored = await keyring.restore(phrase);
            setConfirmed(true);
            setAccount(restored);
          });
        }}
        onBack={() => {
          task.clear();
          setRestoring(false);
        }}
      />
    );
  }
  return (
    <Step title={t.text("moderation.start.title")}>
      <p>{t.text("moderation.start.body")}</p>
      <Notice>{t.text("moderation.start.apart")}</Notice>
      {failure}
      <Actions>
        <Button
          disabled={task.busy}
          onClick={() => {
            task.run(async () => {
              setAccount(await keyring.create());
            });
          }}
        >
          {t.text("moderation.start.create")}
        </Button>
        <Button
          kind="quiet"
          onClick={() => {
            task.clear();
            setRestoring(true);
          }}
        >
          {t.text("moderation.start.haveWords")}
        </Button>
      </Actions>
    </Step>
  );
}
