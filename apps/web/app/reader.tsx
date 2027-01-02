"use client";

import { PublicAccountPage, PublicFailure, PublicThreadPage } from "@social/app/public";
import type { PublicAccount, PublicThread } from "@social/app/public/read";
import { Closed } from "@social/app/welcome";
import type { Locale } from "@social/i18n";
import { I18nProvider } from "@social/ui";

export type Reading =
  | { kind: "thread"; thread: PublicThread; now: number }
  | { kind: "account"; about: PublicAccount; now: number }
  | { kind: "failed" }
  | { kind: "closed" };

/** Una página pública, en el idioma de quien la pide. */
export function Reader({ locale, reading }: { locale: Locale; reading: Reading }) {
  return (
    <I18nProvider locale={locale}>
      {reading.kind === "thread" ? (
        <PublicThreadPage {...reading} />
      ) : reading.kind === "account" ? (
        <PublicAccountPage {...reading} />
      ) : reading.kind === "closed" ? (
        <Closed />
      ) : (
        <PublicFailure />
      )}
    </I18nProvider>
  );
}
