import { useEffect, useState } from "react";

/**
 * La foto de una cuenta. Va siempre junto a su nombre, así que es de adorno. Si no carga, no
 * se dice nada.
 */
export function Avatar(props: {
  cid: string | undefined;
  load: (cid: string) => Promise<string>;
  big?: boolean;
}) {
  const { cid, load } = props;
  const [shown, setShown] = useState<{ cid: string; url: string }>();
  useEffect(() => {
    if (cid === undefined) return;
    let here = true;
    load(cid).then(
      (url) => {
        if (here) setShown({ cid, url });
      },
      () => undefined,
    );
    return () => {
      here = false;
    };
  }, [cid, load]);
  return (
    <span
      className={`flex-none overflow-hidden rounded-full bg-map ${props.big ? "size-20" : "size-7"}`}
    >
      {cid === undefined || shown?.cid !== cid ? null : (
        <img src={shown.url} alt="" className="size-full object-cover" />
      )}
    </span>
  );
}
