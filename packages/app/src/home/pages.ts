import { useEffect, useRef, useState } from "react";

import { codeOf } from "../welcome/errors.ts";

/** Lo que se ha leído de una lista por páginas. */
export interface Pages<T> {
  items: readonly T[];
  /** Con qué pedir más. */
  next: string | undefined;
  state: "loading" | "ready" | "failed";
  code: string | undefined;
}

const EMPTY = { items: [], next: undefined, state: "loading", code: undefined } as const;

/** Pide una página. `cursor` falta en la primera. */
export type ReadPage<T> = (
  cursor: string | undefined,
  signal: AbortSignal,
) => Promise<{ items: readonly T[]; next?: string | undefined }>;

/**
 * Una lista que se lee por páginas. Empieza de nuevo si cambia `about`. Con `kept`, lo que ya
 * se había leído, no pide nada hasta que se lo digan.
 */
export function usePages<T>(
  read: ReadPage<T>,
  about: readonly unknown[],
  kept?: Pages<T>,
): Pages<T> & { more: () => void; refresh: () => void } {
  const [start] = useState(kept);
  const [pages, setPages] = useState<Pages<T>>(start ?? EMPTY);
  const [round, setRound] = useState(0);
  const more = useRef<AbortController>(null);

  const load = (old: Pages<T>, stop: AbortController) => {
    setPages({ ...old, state: "loading", code: undefined });
    read(old.next, stop.signal).then(
      ({ items, next }) => {
        if (stop.signal.aborted) return;
        const all = [...old.items, ...items];
        setPages({ items: all, next, state: "ready", code: undefined });
      },
      (err: unknown) => {
        if (!stop.signal.aborted) setPages({ ...old, state: "failed", code: codeOf(err) });
      },
    );
  };

  useEffect(() => {
    if (round === 0 && start !== undefined) return;
    const stop = new AbortController();
    load(EMPTY, stop);
    return () => {
      stop.abort();
      more.current?.abort();
    };
    // `read` solo depende de esto.
  }, [...about, round]);

  const refresh = () => {
    setRound(round + 1);
  };
  return {
    ...pages,
    refresh,
    more: () => {
      if (pages.next === undefined) {
        refresh();
        return;
      }
      more.current = new AbortController();
      load(pages, more.current);
    },
  };
}
