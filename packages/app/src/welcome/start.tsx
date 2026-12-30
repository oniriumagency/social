import { Button, TextField, useTranslator } from "@social/ui";
import { useState, type ReactNode } from "react";

import { Actions, Step } from "./parts.tsx";

/** Lo que mide un código, sin contar guiones ni espacios. */
const CODE_LENGTH = 32;
const symbols = (code: string) => code.replace(/[^0-9a-z]/gi, "").length;

export function Start(props: {
  busy: boolean;
  failure: ReactNode;
  onCreate: (code: string) => void;
  onRestore: () => void;
}) {
  const t = useTranslator();
  const [code, setCode] = useState("");
  const [wrong, setWrong] = useState(false);
  return (
    <Step title={t.text("welcome.start.title")}>
      <p>{t.text("welcome.start.body")}</p>
      <form
        noValidate
        className="flex flex-col gap-3"
        onSubmit={(event) => {
          event.preventDefault();
          if (symbols(code) === CODE_LENGTH) props.onCreate(code.trim());
          else setWrong(true);
        }}
      >
        <CodeField code={code} wrong={wrong} onChange={setCode} />
        {props.failure}
        <Actions>
          <Button type="submit" disabled={props.busy}>
            {t.text("welcome.start.create")}
          </Button>
          <Button kind="quiet" onClick={props.onRestore}>
            {t.text("welcome.start.haveWords")}
          </Button>
        </Actions>
      </form>
    </Step>
  );
}

export function CodeField(props: {
  code: string;
  wrong?: boolean;
  onChange: (code: string) => void;
}) {
  const t = useTranslator();
  return (
    <>
      <TextField
        label={t.text("welcome.start.code")}
        value={props.code}
        onChange={(event) => props.onChange(event.target.value)}
        error={props.wrong ? t.text("error.code") : undefined}
        autoComplete="off"
        autoCapitalize="characters"
        spellCheck={false}
      />
      <p className="text-muted">{t.text("welcome.start.codeHint")}</p>
    </>
  );
}
