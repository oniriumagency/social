"use client";

import { NotFound } from "@social/app/welcome";
import { pickLocale, type Locale } from "@social/i18n";
import { I18nProvider } from "@social/ui";
import { useEffect, useState } from "react";

/** La de Next trae estilos en línea, que la política de contenido no deja pasar. */
export function NotFoundPage() {
  const [locale, setLocale] = useState<Locale>("es");
  useEffect(() => setLocale(pickLocale(navigator.languages)), []);
  return (
    <I18nProvider locale={locale}>
      <NotFound />
    </I18nProvider>
  );
}
