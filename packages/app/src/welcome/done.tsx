import { ThemePicker, useTranslator, type Theme } from "@social/ui";

import type { HomeZone } from "../home-zone.ts";
import type { ListStatus } from "../list.ts";
import { zoneName } from "../zone-search.ts";
import { Step } from "./parts.tsx";

export function Done(props: {
  status: ListStatus;
  zone: HomeZone;
  /** Hora actual, en segundos. */
  now: number;
  theme: Theme;
  onTheme: (theme: Theme) => void;
}) {
  const t = useTranslator();
  const { validFrom, renewAt } = props.status;
  return (
    <Step title={t.text("welcome.done.title")}>
      <p className="font-bold">
        {validFrom > props.now
          ? t.text("welcome.done.from", { when: t.moment(validFrom * 1000) })
          : t.text("welcome.done.since")}
      </p>
      <p>
        {t.text("welcome.done.zone", { zone: zoneName(props.zone, t.locale) ?? props.zone.id })}
      </p>
      <p>{t.text("welcome.done.renew", { when: t.moment(renewAt * 1000) })}</p>
      <h2 className="pt-4 text-[1.375rem] font-bold">{t.text("welcome.done.look")}</h2>
      <ThemePicker theme={props.theme} onChange={props.onTheme} />
    </Step>
  );
}
