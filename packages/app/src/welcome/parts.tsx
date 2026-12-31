import type { MessageKey } from "@social/i18n";
import { IconButton, useTranslator } from "@social/ui";
import {
  useCallback,
  useEffect,
  useId,
  useRef,
  useState,
  type ReactNode,
  type SubmitEvent,
} from "react";

import { codeOf, messageFor } from "./errors.ts";

/** Una pantalla. Al llegar, el foco va al título: el lector de pantalla dice dónde está. */
export function Step(props: { title: string; children: ReactNode; onBack?: () => void }) {
  const t = useTranslator();
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    heading.current?.focus();
  }, []);
  return (
    <main className="mx-auto flex max-w-130 flex-col gap-5 px-5 py-10">
      {props.onBack === undefined ? null : (
        <IconButton icon="back" label={t.text("action.back")} onClick={props.onBack} />
      )}
      <h1
        ref={heading}
        tabIndex={-1}
        className="text-[2rem] leading-tight font-bold outline-none text-balance"
      >
        {props.title}
      </h1>
      {props.children}
    </main>
  );
}

/** Un aviso que hay que leer antes de seguir. */
export function Notice(props: { children: ReactNode }) {
  return <p className="rounded-3xl rounded-bl-lg bg-here px-5 py-4">{props.children}</p>;
}

export function Actions(props: { children: ReactNode }) {
  return <div className="flex flex-col gap-2.5 pt-2">{props.children}</div>;
}

export interface Task {
  busy: boolean;
  /** Código del último fallo. */
  code: string | undefined;
  /** Hace algo que tarda y anota si falla. Mientras tanto no empieza otra cosa. */
  run(work: () => Promise<void>): void;
  clear(): void;
}

export function useTask(): Task {
  const [busy, setBusy] = useState(false);
  const [code, setCode] = useState<string>();
  const running = useRef(false);
  const run = useCallback((work: () => Promise<void>) => {
    if (running.current) return;
    running.current = true;
    setBusy(true);
    setCode(undefined);
    work()
      .catch((err: unknown) => {
        setCode(codeOf(err));
      })
      .finally(() => {
        running.current = false;
        setBusy(false);
      });
  }, []);
  const clear = useCallback(() => {
    setCode(undefined);
  }, []);
  return { busy, code, run, clear };
}

/** Lo que falló, dicho para una persona. `known` cambia el texto de algún código. */
export function Failure(props: {
  code: string | undefined;
  known?: Readonly<Record<string, MessageKey>>;
}) {
  const t = useTranslator();
  const { code, known } = props;
  return (
    <div role="alert">
      {code === undefined ? null : (
        <p className="rounded-3xl rounded-bl-lg border-3 border-ink px-5 py-4 font-bold">
          {t.text(known?.[code] ?? messageFor(code), { code })}
        </p>
      )}
    </div>
  );
}

/**
 * Un campo para las 24 palabras. Lo escrito se queda en el campo: no pasa por el estado de la
 * interfaz (I-3) y se borra al leerlo. Sin corrector, que en algunos navegadores manda el texto
 * a su fabricante.
 */
export function PhraseField(props: { name: string; label: string }) {
  const id = useId();
  return (
    <div className="flex flex-col gap-1">
      <label htmlFor={id} className="font-bold">
        {props.label}
      </label>
      <textarea
        id={id}
        name={props.name}
        rows={5}
        required
        autoComplete="off"
        autoCapitalize="none"
        autoCorrect="off"
        spellCheck={false}
        className="w-full rounded-3xl border-[1.5px] border-muted bg-ground px-5 py-3 text-ink"
      />
    </div>
  );
}

/** Lee un campo del formulario enviado y lo vacía. */
export function takeField(event: SubmitEvent<HTMLFormElement>, name: string): string {
  const field = event.currentTarget.elements.namedItem(name);
  if (!(field instanceof HTMLTextAreaElement) && !(field instanceof HTMLInputElement)) return "";
  const { value } = field;
  field.value = "";
  return value.trim().replace(/\s+/g, " ");
}
