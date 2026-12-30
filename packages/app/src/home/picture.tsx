import { useTranslator } from "@social/ui";
import { useEffect, useRef, useState } from "react";

import type { GatewayClient } from "../client.ts";

/** Las fotos de una publicación. Se piden al acercarse a la pantalla. */
export function Pictures(props: {
  gateway: Pick<GatewayClient, "image">;
  cids: readonly string[];
}) {
  const { cids, gateway } = props;
  if (cids.length === 0) return null;
  return (
    <div className={`mt-2.5 grid gap-1.5 ${cids.length === 1 ? "" : "grid-cols-2"}`}>
      {cids.map((cid, at) => (
        <Picture
          // La misma foto puede ir dos veces.
          key={`${String(at)}-${cid}`}
          gateway={gateway}
          cid={cid}
          number={at + 1}
          total={cids.length}
        />
      ))}
    </div>
  );
}

function Picture(props: {
  gateway: Pick<GatewayClient, "image">;
  cid: string;
  number: number;
  total: number;
}) {
  const t = useTranslator();
  const { gateway, cid, number, total } = props;
  const frame = useRef<HTMLDivElement>(null);
  const [near, setNear] = useState(false);
  const [url, setUrl] = useState<string>();
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    if (frame.current === null) return;
    const watcher = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) setNear(true);
      },
      { rootMargin: "400px" },
    );
    watcher.observe(frame.current);
    return () => {
      watcher.disconnect();
    };
  }, []);

  useEffect(() => {
    if (!near) return;
    const stop = new AbortController();
    let made: string | undefined;
    gateway.image(cid, stop.signal).then(
      (blob) => {
        if (stop.signal.aborted) return;
        made = URL.createObjectURL(blob);
        setUrl(made);
      },
      () => {
        if (!stop.signal.aborted) setFailed(true);
      },
    );
    return () => {
      stop.abort();
      if (made !== undefined) URL.revokeObjectURL(made);
    };
  }, [gateway, cid, near]);

  // Quien publica no puede describir la foto todavía: el protocolo no tiene dónde.
  const label = t.text("post.photo", { number, total });
  return (
    <div
      ref={frame}
      className={`grid place-items-center overflow-hidden rounded-2xl bg-map ${total === 1 ? "min-h-40" : "aspect-square"}`}
    >
      {failed ? (
        <p className="p-3 text-center text-sm">{t.text("post.photoFailed")}</p>
      ) : url === undefined ? null : (
        <a
          href={url}
          target="_blank"
          rel="noopener"
          className={total === 1 ? "block w-full" : "block size-full"}
        >
          <img
            src={url}
            alt={label}
            className={total === 1 ? "mx-auto max-h-130 object-contain" : "size-full object-cover"}
          />
        </a>
      )}
    </div>
  );
}
