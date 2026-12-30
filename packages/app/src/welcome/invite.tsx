import { Button, useTranslator } from "@social/ui";
import { useState } from "react";

import type { Invitations, OpenedInvite } from "../invitations.ts";
import { Actions, Failure, PhraseField, Step, takeField, useTask } from "./parts.tsx";
import { CodeField } from "./start.tsx";

type Ready = Extract<OpenedInvite, { state: "ready" }>;

/** Comprueba el código y, con la huella o las palabras, inscribe a la persona. */
export function Invite(props: {
  invitations: Invitations;
  /** El que escribió al principio, si no se ha recargado la página. */
  code: string;
  needsPhrase: boolean;
  onDone: () => Promise<void>;
  onAlready: () => void;
}) {
  const t = useTranslator();
  const task = useTask();
  const [code, setCode] = useState(props.code);
  const [invite, setInvite] = useState<Ready>();

  if (invite !== undefined) {
    return (
      <Step key="use" title={t.text("welcome.invite.title")}>
        <p>
          {t.text("welcome.invite.valid", { when: t.moment(invite.expiresAt * 1000) })}{" "}
          {t.text("welcome.invite.body")}
        </p>
        <form
          className="flex flex-col gap-4"
          onSubmit={(event) => {
            event.preventDefault();
            const how = props.needsPhrase ? { phrase: takeField(event, "phrase") } : {};
            task.run(async () => {
              await invite.finish(how);
              await props.onDone();
            });
          }}
        >
          {props.needsPhrase ? (
            <PhraseField name="phrase" label={t.text("welcome.restore.words")} />
          ) : null}
          <Failure code={task.code} />
          <Actions>
            <Button type="submit" disabled={task.busy}>
              {t.text("welcome.invite.use")}
            </Button>
            <Button
              kind="quiet"
              disabled={task.busy}
              onClick={() => {
                task.clear();
                setInvite(undefined);
              }}
            >
              {t.text("welcome.invite.other")}
            </Button>
          </Actions>
        </form>
      </Step>
    );
  }
  return (
    <Step key="check" title={t.text("welcome.invite.title")}>
      <form
        className="flex flex-col gap-4"
        onSubmit={(event) => {
          event.preventDefault();
          task.run(async () => {
            const opened = await props.invitations.open(code.trim());
            if (opened.state === "ready") setInvite(opened);
            else await props.onDone();
          });
        }}
      >
        <CodeField code={code} onChange={setCode} />
        <Failure code={task.code} known={{ E_NOT_FOUND: "error.codeMissing" }} />
        <Actions>
          <Button type="submit" disabled={task.busy || code.trim() === ""}>
            {t.text("welcome.invite.check")}
          </Button>
          <Button kind="quiet" disabled={task.busy} onClick={props.onAlready}>
            {t.text("welcome.invite.already")}
          </Button>
        </Actions>
      </form>
    </Step>
  );
}
