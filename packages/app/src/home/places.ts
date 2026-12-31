import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";

/** Las direcciones de cada pantalla. Van tras `#`: el servidor no las ve. */
export const HREFS = {
  home: "#inicio",
  post: "#publicar",
  following: "#seguidos",
  profile: "#cuenta",
  edit: "#cuenta/editar",
  settings: "#ajustes",
  zone: "#ajustes/zona",
  devices: "#ajustes/navegadores",
  hidden: "#ajustes/ocultas",
} as const;
export type Screen = keyof typeof HREFS;

export const threadHref = (id: string) => `#p/${id}`;
export const accountHref = (account: string) => `#c/${account}`;

export type Place =
  { screen: Screen } | { screen: "thread"; id: string } | { screen: "account"; id: string };

/** Lo que dice la dirección. Lo que no se entiende es el inicio. */
export function readPlace(hash: string): Place {
  const [, kind, id] = /^#([pc])\/([0-9a-f]{64})$/.exec(hash) ?? [];
  if (id !== undefined) return { screen: kind === "p" ? "thread" : "account", id };
  const known = (Object.keys(HREFS) as Screen[]).find((screen) => HREFS[screen] === hash);
  return { screen: known ?? "home" };
}

/** Con una sola dirección para el inicio, que tiene varias. */
function readHash(): string {
  const { hash } = window.location;
  return readPlace(hash).screen === "home" ? HREFS.home : hash;
}

export interface Places {
  place: Place;
  hash: string;
  /** Se llegó volviendo atrás: la pantalla sigue como estaba. */
  isBack: boolean;
  /** Cuántas veces se ha cambiado de pantalla. */
  step: number;
  go: (hash: string) => void;
  /** A la pantalla anterior o, si se empezó aquí, al inicio. */
  back: () => void;
}

/** Dónde se está. Al volver atrás, la pantalla queda a la misma altura. */
export function usePlaces(): Places {
  const [at, setAt] = useState(() => ({ hash: readHash(), isBack: false, step: 0 }));
  /** Por dónde se ha pasado, hasta donde se está. */
  const trail = useRef([at.hash]);
  const heights = useRef(new Map<string, number>());
  /** Se va a una pantalla nueva: sin esto, fue el navegador quien volvió atrás o adelante. */
  const isNew = useRef(false);
  /** Entre dos pantallas, la altura no es de ninguna. */
  const moving = useRef(false);

  useEffect(() => {
    const changed = () => {
      const hash = readHash();
      const isBack = !isNew.current && trail.current.at(-2) === hash;
      isNew.current = false;
      if (isBack) trail.current.pop();
      else trail.current.push(hash);
      moving.current = true;
      setAt(({ step }) => ({ hash, isBack, step: step + 1 }));
    };
    const clicked = (event: MouseEvent) => {
      if (event.ctrlKey || event.metaKey || event.shiftKey) return;
      const link = event.target instanceof Element && event.target.closest("a");
      if (!link) return;
      const target = link.getAttribute("href") ?? "";
      if (target.startsWith("#") && target !== window.location.hash) isNew.current = true;
    };
    const scrolled = () => {
      const here = trail.current.at(-1);
      if (!moving.current && here !== undefined) heights.current.set(here, window.scrollY);
    };
    // El navegador cambiaría la altura antes de que la lista vuelva a estar.
    window.history.scrollRestoration = "manual";
    window.addEventListener("hashchange", changed);
    window.addEventListener("click", clicked);
    window.addEventListener("scroll", scrolled, { passive: true });
    return () => {
      window.removeEventListener("hashchange", changed);
      window.removeEventListener("click", clicked);
      window.removeEventListener("scroll", scrolled);
    };
  }, []);
  useLayoutEffect(() => {
    window.scrollTo(0, at.isBack ? (heights.current.get(at.hash) ?? 0) : 0);
    moving.current = false;
  }, [at]);

  const go = useCallback((hash: string) => {
    if (window.location.hash === hash) return;
    isNew.current = true;
    window.location.hash = hash;
  }, []);
  return {
    ...at,
    place: readPlace(at.hash),
    go,
    back: useCallback(() => {
      if (trail.current.length > 1) window.history.back();
      else go(HREFS.home);
    }, [go]),
  };
}
