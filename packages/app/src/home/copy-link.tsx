import { Button, useTranslator } from "@social/ui";
import { useState } from "react";

/** Copia la dirección pública de algo: se lee sin cuenta. */
export function CopyLink(props: { path: string }) {
  const t = useTranslator();
  const [said, setSaid] = useState<"copied" | "failed">();
  return (
    <div className="flex flex-wrap items-center gap-x-3">
      <Button
        kind="quiet"
        onClick={() => {
          setSaid(undefined);
          navigator.clipboard.writeText(window.location.origin + props.path).then(
            () => {
              setSaid("copied");
            },
            () => {
              setSaid("failed");
            },
          );
        }}
      >
        {t.text("action.copyLink")}
      </Button>
      <p role="status" className="text-sm text-muted">
        {said === undefined ? null : t.text(`link.${said}`)}
      </p>
    </div>
  );
}
