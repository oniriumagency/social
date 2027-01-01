import { imageDigest } from "@social/core/images";
import { useTranslator } from "@social/ui";
import { useEffect, useId, useRef, useState } from "react";

import type { Reported } from "../client.ts";
import { REPORT_REASONS, type ReportReason } from "../mod-actions.ts";
import type { ModDraft } from "../moderator.ts";
import { useTask } from "../welcome/parts.tsx";
import type { Desk } from "./panel.tsx";
import { SignForm } from "./sign.tsx";

interface Choice {
  key: string;
  label: string;
  hint: string;
  /** Lo que se firma. Falta si solo se descartan los reportes. */
  draft?: () => Pick<ModDraft, "target" | "action">;
}

/** Lo que se puede hacer con algo reportado. */
function useChoices({ post, account, profile, target }: Reported): readonly Choice[] {
  const t = useTranslator();
  const choices: Choice[] = [];
  const photos = post === undefined ? [profile?.avatar].filter((c) => c !== undefined) : post.media;
  if (post !== undefined) {
    choices.push(
      {
        key: "hide",
        label: t.text("moderation.hide"),
        hint: t.text("moderation.hideHint"),
        draft: () => ({ action: "hide", target }),
      },
      {
        key: "remove",
        label: t.text("moderation.remove"),
        hint: t.text("moderation.removeHint"),
        draft: () => ({ action: "remove", target }),
      },
    );
  } else if (profile !== undefined) {
    choices.push({
      key: "remove",
      label: t.text("moderation.removeProfile"),
      hint: t.text("moderation.removeProfileHint"),
      draft: () => ({ action: "remove", target: profile.id }),
    });
  }
  [...new Set(photos)].forEach((cid, at, all) => {
    choices.push({
      key: cid,
      label:
        all.length === 1
          ? t.text("moderation.block")
          : t.text("moderation.blockOne", { number: at + 1 }),
      hint: t.text("moderation.blockHint"),
      draft: () => ({ action: "block_media", target: imageDigest(cid) }),
    });
  });
  choices.push(
    {
      key: "suspend",
      label: t.text("moderation.suspend"),
      hint: t.text("moderation.suspendHint"),
      draft: () => ({ action: "suspend", target: account }),
    },
    {
      key: "dismiss",
      label: t.text("moderation.dismiss"),
      hint: t.text("moderation.dismissHint"),
    },
  );
  return choices;
}

/** Escoger qué se hace y por qué, y firmarlo. */
export function Decide(props: {
  item: Reported;
  desk: Desk;
  onCancel: () => void;
  onDone: (said: string) => void;
}) {
  const t = useTranslator();
  const { item, desk } = props;
  const { moderator } = desk;
  const choices = useChoices(item);
  const [picked, setPicked] = useState<string>();
  const [reason, setReason] = useState<ReportReason>(item.reasons[0]?.reason ?? "other");
  const task = useTask();
  const legend = useRef<HTMLLegendElement>(null);
  const field = useId();
  useEffect(() => {
    legend.current?.focus();
  }, []);
  const choice = choices.find(({ key }) => key === picked);
  return (
    <SignForm
      task={task}
      // Descartar no firma nada con la llave principal.
      unlock={choice?.draft === undefined ? "passkey" : desk.unlock}
      action={t.text("moderation.confirm")}
      disabled={choice === undefined}
      onCancel={props.onCancel}
      onSign={(phrase) => {
        if (choice === undefined) return;
        const { draft, label } = choice;
        task.run(async () => {
          if (draft === undefined) await moderator.dismiss(item.target);
          else await moderator.act({ ...draft(), reason }, phrase);
          props.onDone(t.text("moderation.done", { what: label }));
        });
      }}
    >
      <fieldset disabled={task.busy} className="flex flex-col gap-1">
        <legend ref={legend} tabIndex={-1} className="pb-1 font-bold outline-none">
          {t.text("moderation.what")}
        </legend>
        {choices.map(({ key, label, hint }) => (
          <label key={key} className="flex min-h-11 items-start gap-3 py-1.5">
            <input
              type="radio"
              name={field}
              checked={picked === key}
              onChange={() => {
                setPicked(key);
              }}
              className="mt-0.5 size-5 flex-none accent-ink"
            />
            <span>
              <span className="font-medium">{label}</span>
              <span className="block text-sm text-muted">{hint}</span>
            </span>
          </label>
        ))}
      </fieldset>
      {choice?.draft === undefined ? null : (
        <div className="flex flex-col gap-1">
          <label htmlFor={`${field}-why`} className="font-bold">
            {t.text("moderation.why")}
          </label>
          <select
            id={`${field}-why`}
            value={reason}
            disabled={task.busy}
            onChange={(event) => {
              setReason(REPORT_REASONS.find((r) => r === event.target.value) ?? "other");
            }}
            className="min-h-13 w-full rounded-full border-[1.5px] border-muted bg-ground px-5 text-ink"
          >
            {REPORT_REASONS.map((code) => (
              <option key={code} value={code}>
                {t.text(`report.reason.${code}`)}
              </option>
            ))}
          </select>
          <p className="text-sm text-muted">{t.text("moderation.whyHint")}</p>
        </div>
      )}
    </SignForm>
  );
}
