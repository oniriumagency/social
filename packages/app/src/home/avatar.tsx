import { useEffect, useState } from "react";

/** La foto de una cuenta, pequeña y junto a su nombre. Si no carga, no se dice nada. */
export function Avatar(props: { cid: string; load: (cid: string) => Promise<string> }) {
  const { cid, load } = props;
  const [url, setUrl] = useState<string>();
  useEffect(() => {
    let here = true;
    load(cid).then(
      (made) => {
        if (here) setUrl(made);
      },
      () => undefined,
    );
    return () => {
      here = false;
    };
  }, [cid, load]);
  return (
    <span className="size-7 flex-none overflow-hidden rounded-full bg-map">
      {url === undefined ? null : <img src={url} alt="" className="size-full object-cover" />}
    </span>
  );
}
