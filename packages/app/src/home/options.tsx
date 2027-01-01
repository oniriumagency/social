import { Button, IconButton, TextArea, useTranslator } from "@social/ui";
import { useEffect, useRef, useState } from "react";

import { REPORT_REASONS, type ReportReason } from "../mod-actions.ts";
import { countLetters, MAX_NOTE, type Publisher } from "../publish.ts";
import { Failure, useTask } from "../welcome/parts.tsx";
import type { Social } from "./social.tsx";

/** Lo que se puede hacer frente a otra persona: silenciar, bloquear y reportar. */
export function Options(props: {
  account: string;
  /** La publicación desde la que se abrió. Sin ella, se reporta la cuenta. */
  post?: string;
  social: Social;
  publisher: Publisher;
  onClose: () => void;
}) {
  const t = useTranslator();
  const { account, social } = props;
  const [step, setStep] = useState<"menu" | "report" | "reported">("menu");
  const title = useRef<HTMLParagraphElement>(null);
  /** Desde dónde se abrió: ahí vuelve el foco. */
  const opener = useRef<Element>(null);
  useEffect(() => {
    opener.current ??= document.activeElement;
    title.current?.focus();
  }, [step]);
  const close = () => {
    props.onClose();
    if (opener.current instanceof HTMLElement) opener.current.focus();
  };
  const name = social.nameOf(account);
  const how = social.hiddenAs(account);

  return (
    <section
      aria-label={t.text("options.title", { name })}
      className="my-2.5 flex flex-col gap-4 rounded-3xl border-2 border-ink px-5 py-4"
    >
      <div className="flex items-start gap-2">
        <p ref={title} tabIndex={-1} className="flex-1 pt-2 font-bold wrap-anywhere outline-none">
          {step === "menu"
            ? name
            : step === "report"
              ? t.text(props.post === undefined ? "report.account" : "report.post", { name })
              : t.text("report.done")}
        </p>
        <IconButton icon="close" label={t.text("action.close")} onClick={close} />
      </div>
      {step === "report" ? (
        <Report
          target={props.post ?? account}
          publisher={props.publisher}
          onDone={() => {
            setStep("reported");
          }}
        />
      ) : (
        <>
          {how === "blocked" ? null : (
            <>
              {how === "muted" ? null : (
                <Choice
                  action={t.text("options.mute")}
                  hint={t.text("options.muteHint")}
                  onClick={() => {
                    props.onClose();
                    social.hide(account, "muted");
                  }}
                />
              )}
              <Choice
                action={t.text("options.block")}
                hint={t.text("options.blockHint")}
                onClick={() => {
                  props.onClose();
                  social.hide(account, "blocked");
                }}
              />
            </>
          )}
          {step === "reported" ? null : (
            <Choice
              action={t.text("options.report")}
              hint={t.text("options.reportHint")}
              onClick={() => {
                setStep("report");
              }}
            />
          )}
        </>
      )}
    </section>
  );
}

function Choice(props: { action: string; hint: string; onClick: () => void }) {
  return (
    <div className="flex flex-col items-start gap-1.5">
      <Button kind="secondary" onClick={props.onClick}>
        {props.action}
      </Button>
      <p className="text-sm text-muted">{props.hint}</p>
    </div>
  );
}

function Report(props: { target: string; publisher: Publisher; onDone: () => void }) {
  const t = useTranslator();
  const [reason, setReason] = useState<ReportReason>();
  const [note, setNote] = useState("");
  const task = useTask();
  const letters = countLetters(note);
  return (
    <form
      className="flex flex-col gap-4"
      onSubmit={(event) => {
        event.preventDefault();
        if (reason === undefined) return;
        task.run(async () => {
          await props.publisher.report({ target: props.target, reason, note });
          props.onDone();
        });
      }}
    >
      <fieldset disabled={task.busy} className="flex flex-col">
        <legend className="pb-1 font-bold">{t.text("report.reason")}</legend>
        {REPORT_REASONS.map((code) => (
          <label key={code} className="flex min-h-11 items-center gap-3">
            <input
              type="radio"
              name="reason"
              checked={reason === code}
              onChange={() => {
                setReason(code);
              }}
              className="size-5 flex-none accent-ink"
            />
            {t.text(`report.reason.${code}`)}
          </label>
        ))}
      </fieldset>
      <TextArea
        label={t.text("report.note")}
        rows={3}
        value={note}
        disabled={task.busy}
        aria-invalid={letters > MAX_NOTE || undefined}
        hint={
          letters > MAX_NOTE
            ? t.text("compose.over", { count: letters - MAX_NOTE })
            : t.text("compose.letters", { count: letters, max: MAX_NOTE })
        }
        onChange={(event) => {
          setNote(event.target.value);
        }}
      />
      <p className="text-sm text-muted">{t.text("report.privacy")}</p>
      <Failure code={task.code} />
      <Button type="submit" disabled={task.busy || reason === undefined || letters > MAX_NOTE}>
        {t.text(task.busy ? "report.sending" : "report.send")}
      </Button>
    </form>
  );
}
