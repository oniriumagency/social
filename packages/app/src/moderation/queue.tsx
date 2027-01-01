import { Button, useTranslator } from "@social/ui";
import { useState } from "react";

import type { Reported } from "../client.ts";
import { usePages } from "../home/pages.ts";
import { Notice } from "../welcome/parts.tsx";
import { Decide } from "./decide.tsx";
import type { Desk } from "./panel.tsx";
import { ShownAccount, ShownPost } from "./shown.tsx";

/** Lo que la gente reportó y espera una decisión. */
export function Queue({ desk }: { desk: Desk }) {
  const t = useTranslator();
  const { moderator } = desk;
  const [waiting, setWaiting] = useState(0);
  const [open, setOpen] = useState<string>();
  const pages = usePages<Reported>(
    async (_cursor, signal) => {
      const queue = await moderator.reports(signal);
      if (!signal.aborted) setWaiting(queue.waiting);
      return { items: queue.items };
    },
    [moderator],
  );
  const { items, state } = pages;
  const rest = waiting - items.length;
  return (
    <>
      <ul aria-label={t.text("moderation.reports")} className="flex flex-col gap-5">
        {items.map((item) => (
          <li
            key={item.target}
            className="flex flex-col gap-3 rounded-3xl border-2 border-line p-4"
          >
            <Summary item={item} now={desk.now()} />
            {item.post === undefined ? (
              <ShownAccount gateway={desk.gateway} item={item} />
            ) : (
              <ShownPost
                gateway={desk.gateway}
                post={item.post}
                name={item.profile?.name}
                now={desk.now()}
              />
            )}
            {open === item.target ? (
              <Decide
                item={item}
                desk={desk}
                onCancel={() => {
                  setOpen(undefined);
                }}
                onDone={(said) => {
                  setOpen(undefined);
                  desk.onDone(said);
                  pages.refresh();
                }}
              />
            ) : (
              <Button
                kind="secondary"
                onClick={() => {
                  setOpen(item.target);
                }}
              >
                {t.text("moderation.decide")}
              </Button>
            )}
          </li>
        ))}
      </ul>
      <div role="status">
        {state === "loading" ? <p>{t.text("feed.loading")}</p> : null}
        {state === "ready" && items.length === 0 ? (
          <Notice>{t.text("moderation.nothing")}</Notice>
        ) : null}
        {state === "ready" && rest > 0 ? (
          <p>{t.text("moderation.rest", { count: t.count(rest) })}</p>
        ) : null}
      </div>
      {desk.failed(pages.code)}
      {state === "loading" ? null : (
        <Button kind="quiet" onClick={pages.refresh}>
          {t.text(state === "failed" ? "action.retry" : "moderation.refresh")}
        </Button>
      )}
    </>
  );
}

/** Cuánta gente lo reportó, por qué y qué contó. Nunca quién. */
function Summary({ item, now }: { item: Reported; now: number }) {
  const t = useTranslator();
  const { people, reasons, notes } = item;
  const what = item.post === undefined ? "Account" : "Post";
  return (
    <div className="flex flex-col gap-1.5">
      <h2 className="font-bold">
        {t.text(`moderation.${people === 1 ? "one" : "many"}${what}`, { count: t.count(people) })}
      </h2>
      <p className="text-sm text-muted">
        {t.text("moderation.since", { ago: t.ago(item.since * 1000, now * 1000) })}
      </p>
      <ul className="text-sm">
        {reasons.map(({ reason, people: count }) => (
          <li key={reason}>
            {t.text(`report.reason.${reason}`)} · {t.count(count)}
          </li>
        ))}
      </ul>
      {notes.length === 0 ? null : (
        <details className="text-sm">
          <summary className="w-fit cursor-pointer py-1 font-medium">
            {t.text("moderation.notes", { count: notes.length })}
          </summary>
          <ul className="flex flex-col gap-2 pt-1">
            {notes.map((note, at) => (
              <li
                // Dos personas pueden escribir lo mismo, y la lista no cambia.
                key={at}
                dir="auto"
                className="rounded-2xl bg-here px-4 py-2.5 whitespace-pre-wrap wrap-anywhere"
              >
                {note}
              </li>
            ))}
          </ul>
        </details>
      )}
    </div>
  );
}
