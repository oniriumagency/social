import { Button, IconButton, useTranslator } from "@social/ui";
import { useRef, useState } from "react";

import type { ListStatus } from "../list.ts";
import type { Publisher } from "../publish.ts";
import { Notice } from "../welcome/parts.tsx";
import { Timeline, type Reading } from "./timeline.tsx";

/** Lo que publica la gente que se sigue. */
export function Following(props: {
  reading: Reading;
  publisher: Publisher;
  status: ListStatus;
  onBack: () => void;
}) {
  const t = useTranslator();
  const { reading, status } = props;
  const heading = useRef<HTMLHeadingElement>(null);
  const [round, setRound] = useState(0);
  const early = status.validFrom > reading.now();
  return (
    <main className="mx-auto max-w-150 px-4 pt-2 pb-8">
      <div className="flex items-center gap-1">
        <IconButton icon="back" label={t.text("action.back")} onClick={props.onBack} />
        <h1 ref={heading} tabIndex={-1} className="flex-1 text-xl font-bold outline-none">
          {t.text("following.title")}
        </h1>
        {early ? null : (
          <Button
            kind="quiet"
            onClick={() => {
              reading.kept.delete(reading.hash);
              setRound(round + 1);
            }}
          >
            {t.text("feed.refresh")}
          </Button>
        )}
      </div>
      {early ? (
        <Notice>{t.text("profile.from", { when: t.moment(status.validFrom * 1000) })}</Notice>
      ) : (
        <Timeline
          key={round}
          reading={reading}
          heading={heading}
          read={(options, signal) => props.publisher.followingFeed(options, signal)}
          isFrom={reading.social.mayFollow}
          empty={t.text("following.empty")}
        />
      )}
    </main>
  );
}
