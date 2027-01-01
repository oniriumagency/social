import { Button, ThemePicker, useTranslator, type Theme } from "@social/ui";
import type { ReactNode } from "react";

import type { HomeZone } from "../home-zone.ts";
import type { ListStatus } from "../list.ts";
import { zoneName } from "../zone-search.ts";
import { Actions, Step } from "./parts.tsx";

export function Done(props: {
  /** Por defecto, el de una cuenta recién creada. */
  title?: string;
  status: ListStatus;
  zone: HomeZone;
  /** Hora actual, en segundos. */
  now: number;
  theme: Theme;
  onTheme: (theme: Theme) => void;
  /** Entrar a leer y publicar. */
  onEnter?: (() => void) | undefined;
  onBack?: () => void;
  /** Lo demás que se puede cambiar. */
  children?: ReactNode;
}) {
  const t = useTranslator();
  const { validFrom, renewAt } = props.status;
  return (
    <Step
      title={props.title ?? t.text("welcome.done.title")}
      {...(props.onBack === undefined ? {} : { onBack: props.onBack })}
    >
      <p className="font-bold">
        {validFrom > props.now
          ? t.text("welcome.done.from", { when: t.moment(validFrom * 1000) })
          : t.text("welcome.done.since")}
      </p>
      <p>
        {t.text("welcome.done.zone", { zone: zoneName(props.zone, t.locale) ?? props.zone.id })}
      </p>
      <p>{t.text("welcome.done.renew", { when: t.moment(renewAt * 1000) })}</p>
      {props.children}
      <h2 className="pt-4 text-[1.375rem] font-bold">{t.text("welcome.done.look")}</h2>
      <ThemePicker theme={props.theme} onChange={props.onTheme} />
      {props.onEnter === undefined ? null : (
        <Actions>
          <Button onClick={props.onEnter}>{t.text("welcome.done.enter")}</Button>
        </Actions>
      )}
    </Step>
  );
}
