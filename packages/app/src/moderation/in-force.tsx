import { Button, useTranslator } from "@social/ui";
import { useState } from "react";

import type { InForce } from "../client.ts";
import { usePages } from "../home/pages.ts";
import { suspendedUntil } from "../mod-actions.ts";
import { Notice, useTask } from "../welcome/parts.tsx";
import type { Desk } from "./panel.tsx";
import { ShownPost, useName } from "./shown.tsx";
import { SignForm } from "./sign.tsx";

/** Lo oculto, suspendido y bloqueado ahora, para deshacerlo. */
export function InForceList({ desk }: { desk: Desk }) {
  const t = useTranslator();
  const { moderator } = desk;
  const [open, setOpen] = useState<string>();
  const pages = usePages<InForce>(
    async (cursor, signal) => {
      const page = await moderator.inForce(cursor === undefined ? {} : { cursor }, signal);
      return { items: page.actions, next: page.next };
    },
    [moderator],
  );
  const { items, state, next } = pages;
  return (
    <>
      <p>{t.text("moderation.inForceBody")}</p>
      <ul aria-label={t.text("moderation.inForce")} className="flex flex-col gap-5">
        {items.map((item) => (
          <li
            key={item.action.id}
            className="flex flex-col gap-3 rounded-3xl border-2 border-line p-4"
          >
            <About item={item} desk={desk} />
            {open === item.action.id ? (
              <Undo
                item={item}
                desk={desk}
                onCancel={() => {
                  setOpen(undefined);
                }}
                onDone={() => {
                  setOpen(undefined);
                  desk.onDone(t.text("moderation.undone"));
                  pages.refresh();
                }}
              />
            ) : (
              <Button
                kind="secondary"
                onClick={() => {
                  setOpen(item.action.id);
                }}
              >
                {t.text("action.undo")}
              </Button>
            )}
          </li>
        ))}
      </ul>
      <div role="status">
        {state === "loading" ? <p>{t.text("feed.loading")}</p> : null}
        {state === "ready" && items.length === 0 ? (
          <Notice>{t.text("moderation.noneInForce")}</Notice>
        ) : null}
      </div>
      {desk.failed(pages.code)}
      {state === "failed" || (state === "ready" && next !== undefined) ? (
        <Button kind="secondary" onClick={pages.more}>
          {t.text(state === "failed" ? "action.retry" : "feed.more")}
        </Button>
      ) : null}
    </>
  );
}

function About({ item, desk }: { item: InForce; desk: Desk }) {
  const t = useTranslator();
  const nameOf = useName();
  const { action, post } = item;
  const now = desk.now();
  return (
    <div className="flex flex-col gap-1.5">
      <h2 className="font-bold wrap-anywhere">
        {action.action === "suspend"
          ? t.text("moderation.isSuspended", {
              name: nameOf(action.target),
              until: t.moment(suspendedUntil(action) * 1000),
            })
          : action.action === "block_media"
            ? t.text("moderation.isBlocked", { code: action.target.slice(0, 8) })
            : t.text("moderation.isHidden")}
      </h2>
      <p className="text-sm text-muted">
        {t.text(`report.reason.${action.reason}`)} · {t.ago(action.createdAt * 1000, now * 1000)}
      </p>
      {post === undefined ? null : (
        <>
          <ShownPost hidePictures gateway={desk.gateway} post={post} now={now} />
          {post.media.length === 0 ? null : (
            <p className="text-sm text-muted">{t.text("moderation.noPictures")}</p>
          )}
        </>
      )}
    </div>
  );
}

function Undo(props: { item: InForce; desk: Desk; onCancel: () => void; onDone: () => void }) {
  const t = useTranslator();
  const { desk } = props;
  const { target, reason, createdAt } = props.item.action;
  const task = useTask();
  return (
    <SignForm
      task={task}
      unlock={desk.unlock}
      action={t.text("moderation.undoNow")}
      onCancel={props.onCancel}
      onSign={(phrase) => {
        task.run(async () => {
          const draft = { target, action: "restore", reason, after: createdAt } as const;
          await desk.moderator.act(draft, phrase);
          props.onDone();
        });
      }}
    >
      <p>{t.text("moderation.undoHint")}</p>
    </SignForm>
  );
}
