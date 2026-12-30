import { createContext, useContext, useMemo, type ReactNode } from "react";

import { createTranslator, type Locale, type Translator } from "@social/i18n";

const TranslatorContext = createContext<Translator>(createTranslator("es"));

/** El idioma de todo lo que hay dentro. Sin él, español. */
export function I18nProvider(props: { locale: Locale; children: ReactNode }) {
  const translator = useMemo(() => createTranslator(props.locale), [props.locale]);
  return <TranslatorContext value={translator}>{props.children}</TranslatorContext>;
}

export const useTranslator = (): Translator => useContext(TranslatorContext);
