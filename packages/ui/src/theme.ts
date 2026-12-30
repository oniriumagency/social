// El color y el modo que escoge cada persona. Se guardan en el dispositivo y no se publican.

export const PALETTES = ["maiz", "cerros", "cielo", "mora", "grafito"] as const;
export type Palette = (typeof PALETTES)[number];

export const MODES = ["system", "light", "dark"] as const;
export type Mode = (typeof MODES)[number];

export interface Theme {
  palette: Palette;
  mode: Mode;
}

export const DEFAULT_THEME: Theme = { palette: "maiz", mode: "system" };

const KEY = "social.theme";

const oneOf = <T extends string>(options: readonly T[], value: unknown, fallback: T): T =>
  options.find((option) => option === value) ?? fallback;

/** Lo guardado, o lo de fábrica si no hay nada, está dañado o el navegador no deja leer. */
export function loadTheme(storage: () => Storage = () => localStorage): Theme {
  try {
    const saved: unknown = JSON.parse(storage().getItem(KEY) ?? "null");
    if (typeof saved !== "object" || saved === null) return DEFAULT_THEME;
    const { palette, mode } = saved as Partial<Record<keyof Theme, unknown>>;
    return {
      palette: oneOf(PALETTES, palette, DEFAULT_THEME.palette),
      mode: oneOf(MODES, mode, DEFAULT_THEME.mode),
    };
  } catch {
    return DEFAULT_THEME;
  }
}

/** Devuelve si se pudo guardar. Si no, el tema vale hasta cerrar la página. */
export function saveTheme(theme: Theme, storage: () => Storage = () => localStorage): boolean {
  try {
    storage().setItem(KEY, JSON.stringify(theme));
    return true;
  } catch {
    return false;
  }
}

/** Pinta la página. Los colores están en `palettes.css`. */
export function applyTheme(theme: Theme, root: HTMLElement = document.documentElement): void {
  root.dataset["palette"] = theme.palette;
  if (theme.mode === "system") delete root.dataset["mode"];
  else root.dataset["mode"] = theme.mode;
}
