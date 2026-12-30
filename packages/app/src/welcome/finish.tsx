import { Button, useTranslator } from "@social/ui";
import { useEffect, useState } from "react";

import type { Preparation } from "../list.ts";
import type { WelcomeServices } from "./services.ts";
import { DEVICE_LABEL } from "./services.ts";
import { codeOf } from "./errors.ts";
import { Actions, Failure, Notice, PhraseField, Step, takeField, useTask } from "./parts.tsx";

type Pending = Exclude<Preparation, { state: "listed" }>;

/** El alta y la renovación, que son lo mismo. */
export function Finish(props: {
  services: Pick<WelcomeServices, "invitations" | "membership">;
  needsPhrase: boolean;
  renewing: boolean;
  onDone: () => Promise<void>;
  /** La cuenta no está en la lista: hace falta una invitación. */
  onInvite: (() => void) | undefined;
}) {
  const t = useTranslator();
  const { onDone, onInvite, needsPhrase, renewing } = props;
  const { invitations, membership } = props.services;
  const task = useTask();
  const [pending, setPending] = useState<Pending>();
  const [code, setCode] = useState<string>();
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    const stop = new AbortController();
    const prepare = async () => {
      // Lo que se quedó a medias, primero.
      await invitations.retry(stop.signal);
      const next = await membership.prepare(stop.signal);
      if (stop.signal.aborted) return;
      if (next.state === "listed") await onDone();
      else setPending(next);
    };
    prepare().catch((err: unknown) => {
      if (!stop.signal.aborted) setCode(codeOf(err));
    });
    return () => {
      stop.abort();
    };
  }, [invitations, membership, onDone, attempt]);

  const again = () => {
    task.clear();
    setCode(undefined);
    setPending(undefined);
    setAttempt(attempt + 1);
  };

  if (pending?.state === "waiting") {
    return (
      <Step key="wait" title={t.text("welcome.wait.title")}>
        <p>{t.text("welcome.wait.body")}</p>
        <Notice>{t.text("welcome.wait.until", { when: t.moment(pending.until * 1000) })}</Notice>
        <Actions>
          <Button kind="secondary" onClick={again}>
            {t.text("welcome.wait.check")}
          </Button>
        </Actions>
      </Step>
    );
  }
  const failed = task.code ?? code;
  return (
    <Step
      key="finish"
      title={t.text(renewing ? "welcome.finish.renewTitle" : "welcome.finish.title")}
    >
      <p role="status">
        {failed !== undefined
          ? null
          : task.busy
            ? t.text("welcome.finish.working")
            : t.text(pending === undefined ? "welcome.finish.loading" : "welcome.finish.ready")}
      </p>
      <Failure code={failed} />
      {failed === undefined ? null : (
        <Actions>
          <Button onClick={again}>{t.text("action.retry")}</Button>
          {onInvite !== undefined && failed === "E_CRYPTO_NOT_A_MEMBER" ? (
            <Button kind="secondary" onClick={onInvite}>
              {t.text("welcome.invite.title")}
            </Button>
          ) : null}
        </Actions>
      )}
      {pending === undefined || failed !== undefined ? null : (
        <form
          className="flex flex-col gap-4"
          onSubmit={(event) => {
            event.preventDefault();
            const phrase = needsPhrase ? { phrase: takeField(event, "phrase") } : {};
            task.run(async () => {
              await pending.finish({ label: DEVICE_LABEL, ...phrase });
              await onDone();
            });
          }}
        >
          {needsPhrase ? (
            <PhraseField name="phrase" label={t.text("welcome.restore.words")} />
          ) : null}
          <Actions>
            <Button type="submit" disabled={task.busy}>
              {t.text(renewing ? "welcome.finish.renew" : "welcome.finish.go")}
            </Button>
          </Actions>
        </form>
      )}
    </Step>
  );
}
