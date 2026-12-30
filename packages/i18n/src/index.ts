// Textos de la interfaz (docs/12, F1-T16). Ningún componente lleva texto fijo: lo pide aquí.

import { en } from "./en.ts";
import { es } from "./es.ts";

export type MessageKey = keyof typeof es;
export type Messages = Readonly<Record<MessageKey, string>>;

export const LOCALES = ["es", "en"] as const;
export type Locale = (typeof LOCALES)[number];

const MESSAGES: Readonly<Record<Locale, Messages>> = { es, en };

/** El primer idioma del dispositivo que tengamos; si no hay ninguno, español. */
export function pickLocale(languages: readonly string[]): Locale {
  for (const language of languages) {
    const base = language.toLowerCase().split("-")[0];
    const found = LOCALES.find((locale) => locale === base);
    if (found) return found;
  }
  return "es";
}

export interface Translator {
  readonly locale: Locale;
  /** El texto de una clave, con sus `{huecos}` rellenos. */
  text(key: MessageKey, values?: Readonly<Record<string, string | number>>): string;
  /** Un número corto: 1234 es «1,2 mil» en español y «1.2K» en inglés. */
  count(value: number): string;
  /** Hace cuánto pasó algo. Las fechas en milisegundos. */
  ago(at: number, now: number): string;
  /** Un día y una hora: «30 dic, 3:00 p. m.». En milisegundos. */
  moment(at: number): string;
}

const MINUTE = 60_000;
const UNITS = [
  ["day", 24 * 60 * MINUTE],
  ["hour", 60 * MINUTE],
  ["minute", MINUTE],
] as const;

export function createTranslator(locale: Locale): Translator {
  const messages = MESSAGES[locale];
  const compact = new Intl.NumberFormat(locale, { notation: "compact" });
  const relative = new Intl.RelativeTimeFormat(locale, { style: "narrow", numeric: "auto" });
  const moment = new Intl.DateTimeFormat(locale, {
    day: "numeric",
    month: "short",
    hour: "numeric",
    minute: "2-digit",
  });
  const date = new Intl.DateTimeFormat(locale, { dateStyle: "medium" });

  return {
    locale,
    text(key, values = {}) {
      return messages[key].replace(/\{(\w+)\}/g, (hole, name: string) => {
        const value = values[name];
        return value === undefined ? hole : String(value);
      });
    },
    count: (value) => compact.format(value),
    moment: (at) => moment.format(at),
    ago(at, now) {
      // Un reloj adelantado no debe decir «dentro de 2 min».
      const elapsed = Math.max(0, now - at);
      if (elapsed >= 7 * 24 * 60 * MINUTE) return date.format(at);
      for (const [unit, size] of UNITS) {
        if (elapsed >= size) return relative.format(-Math.floor(elapsed / size), unit);
      }
      return relative.format(0, "second");
    },
  };
}
