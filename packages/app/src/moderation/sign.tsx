import { Button, useTranslator } from "@social/ui";
import type { ReactNode } from "react";

import type { KeyringStatus } from "../keyring.ts";
import { Actions, Failure, PhraseField, takeField, type Task } from "../welcome/parts.tsx";

/** Un formulario que termina firmando con huella, PIN o las 24 palabras. */
export function SignForm(props: {
  task: Task;
  unlock: KeyringStatus["unlock"];
  /** Lo que dice el botón. */
  action: string;
  /** Falta algo por escoger. */
  disabled?: boolean;
  children?: ReactNode;
  onSign: (phrase: string | undefined) => void;
  onCancel?: () => void;
}) {
  const t = useTranslator();
  const { task, unlock } = props;
  return (
    <form
      className="flex flex-col gap-4"
      onSubmit={(event) => {
        event.preventDefault();
        props.onSign(unlock === "phrase" ? takeField(event, "phrase") : undefined);
      }}
    >
      {props.children}
      {unlock === "phrase" ? (
        <PhraseField name="phrase" label={t.text("moderation.words")} />
      ) : null}
      <Failure code={task.code} />
      <Actions>
        <Button type="submit" disabled={task.busy || props.disabled}>
          {task.busy ? t.text("moderation.signing") : props.action}
        </Button>
        {props.onCancel === undefined ? null : (
          <Button kind="quiet" disabled={task.busy} onClick={props.onCancel}>
            {t.text("action.cancel")}
          </Button>
        )}
      </Actions>
    </form>
  );
}
