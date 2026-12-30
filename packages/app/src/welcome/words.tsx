import { Button, TextField, useTranslator } from "@social/ui";
import { useEffect, useRef, useState, type ReactNode } from "react";

import type { PendingAccount } from "../keyring.ts";
import { Actions, Notice, PhraseField, Step, takeField, type Task } from "./parts.tsx";

const WORDS = 24;
const ASKED = 4;

/** Enseña las palabras y comprueba que la persona las copió. */
export function Words(props: { account: PendingAccount; onDone: () => void }) {
  const [checking, setChecking] = useState(false);
  return checking ? (
    <Confirm {...props} onBack={() => setChecking(false)} />
  ) : (
    <Show {...props} onDone={() => setChecking(true)} />
  );
}

function Show({ account, onDone }: { account: PendingAccount; onDone: () => void }) {
  const t = useTranslator();
  const list = useRef<HTMLOListElement>(null);
  // Se escriben directo en la página, sin pasar por el estado de la interfaz (I-3).
  useEffect(() => {
    const items = list.current;
    account
      .phrase(t.locale)
      .split(" ")
      .forEach((word, i) => {
        const slot = items?.children[i]?.lastElementChild;
        if (slot) slot.textContent = word;
      });
    return () => {
      for (const item of items?.children ?? []) item.lastElementChild?.replaceChildren();
    };
  }, [account, t.locale]);
  return (
    <Step title={t.text("welcome.words.title")}>
      <p>{t.text("welcome.words.why")}</p>
      <Notice>{t.text("welcome.words.care")}</Notice>
      <ol
        ref={list}
        aria-label={t.text("welcome.words.list")}
        translate="no"
        className="grid grid-flow-col grid-cols-2 grid-rows-12 gap-x-6 gap-y-1.5"
      >
        {Array.from({ length: WORDS }, (_, i) => (
          <li key={i} className="flex min-w-0 gap-2.5">
            <span className="w-6 flex-none text-right text-muted">{i + 1}</span>
            <span className="min-w-0 font-bold break-words" />
          </li>
        ))}
      </ol>
      <Actions>
        <Button onClick={onDone}>{t.text("welcome.words.done")}</Button>
      </Actions>
    </Step>
  );
}

/** Cuatro lugares distintos, en orden. */
function pick(): number[] {
  const places = Array.from({ length: WORDS }, (_, i) => i);
  while (places.length > ASKED) places.splice(Math.floor(Math.random() * places.length), 1);
  return places;
}

function Confirm(props: { account: PendingAccount; onDone: () => void; onBack: () => void }) {
  const t = useTranslator();
  const [asked] = useState(pick);
  const [wrong, setWrong] = useState(false);
  return (
    <Step title={t.text("welcome.confirm.title")}>
      <p>{t.text("welcome.confirm.body")}</p>
      <form
        className="flex flex-col gap-4"
        onSubmit={(event) => {
          event.preventDefault();
          // Lo que escribió la persona, en su sitio. Quien decide es el núcleo.
          const words = props.account.phrase(t.locale).split(" ");
          for (const place of asked) words[place] = takeField(event, `word-${String(place)}`);
          if (props.account.confirm(words.join(" "))) props.onDone();
          else setWrong(true);
        }}
      >
        {asked.map((place) => (
          <TextField
            key={place}
            name={`word-${String(place)}`}
            label={t.text("welcome.confirm.word", { number: place + 1 })}
            required
            autoComplete="off"
            autoCapitalize="none"
            spellCheck={false}
          />
        ))}
        <div role="alert" className="font-bold">
          {wrong ? t.text("welcome.confirm.wrong") : null}
        </div>
        <Actions>
          <Button type="submit">{t.text("action.continue")}</Button>
          <Button kind="quiet" onClick={props.onBack}>
            {t.text("welcome.confirm.again")}
          </Button>
        </Actions>
      </form>
    </Step>
  );
}

/** Entrar con una cuenta que ya existe. */
export function Restore(props: {
  task: Task;
  failure: ReactNode;
  onPhrase: (phrase: string) => void;
  onBack: () => void;
}) {
  const t = useTranslator();
  return (
    <Step title={t.text("welcome.restore.title")}>
      <p>{t.text("welcome.restore.body")}</p>
      <form
        className="flex flex-col gap-4"
        onSubmit={(event) => {
          event.preventDefault();
          props.onPhrase(takeField(event, "phrase"));
        }}
      >
        <PhraseField name="phrase" label={t.text("welcome.restore.words")} />
        {props.failure}
        <Actions>
          <Button type="submit" disabled={props.task.busy}>
            {t.text("action.continue")}
          </Button>
          <Button kind="quiet" onClick={props.onBack}>
            {t.text("action.back")}
          </Button>
        </Actions>
      </form>
    </Step>
  );
}
