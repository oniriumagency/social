import type { Zone, ZoneCredits, ZoneLevel } from "@social/core/zones";
import type { MessageKey } from "@social/i18n";
import { Button, TextField, useTranslator } from "@social/ui";
import { useEffect, useState } from "react";

import { codeOf } from "./welcome/errors.ts";
import { Failure } from "./welcome/parts.tsx";
import { searchZones } from "./zone-search.ts";
import type { ZoneFinder } from "./zones.ts";

export const SCALE: Readonly<Record<ZoneLevel, MessageKey>> = {
  0: "scale.global",
  1: "scale.continent",
  2: "scale.country",
  3: "scale.city",
  4: "scale.locality",
  5: "scale.neighborhood",
};

export interface Catalog {
  /** Vacía mientras llega. */
  zones: readonly Zone[];
  credits: ZoneCredits | undefined;
  /** Código del último fallo. */
  code: string | undefined;
  retry: () => void;
}

/** La lista de todas las zonas, que se baja entera (ADR-050). */
export function useCatalog(finder: ZoneFinder): Catalog {
  const [zones, setZones] = useState<readonly Zone[]>([]);
  const [credits, setCredits] = useState<ZoneCredits>();
  const [code, setCode] = useState<string>();
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    const stop = new AbortController();
    const load = async () => {
      setCredits(await finder.credits());
      setZones(await finder.list(stop.signal));
      setCode(undefined);
    };
    load().catch((err: unknown) => {
      if (!stop.signal.aborted) setCode(codeOf(err));
    });
    return () => {
      stop.abort();
    };
  }, [finder, attempt]);
  return { zones, credits, code, retry: () => setAttempt(attempt + 1) };
}

/** Buscar una zona por su nombre. La búsqueda se hace aquí: el servidor no se entera. */
export function ZoneSearch(props: {
  catalog: Catalog;
  onChoose: (zone: Zone) => void;
  /** Lo que se dice cuando no hay ninguna búsqueda. */
  status?: string | undefined;
}) {
  const t = useTranslator();
  const { zones, code, retry } = props.catalog;
  const [query, setQuery] = useState("");
  const found = searchZones(zones, query, t.locale);
  return (
    <>
      <TextField
        type="search"
        label={t.text("welcome.zone.search")}
        value={query}
        onChange={(event) => setQuery(event.target.value)}
        autoComplete="off"
        spellCheck={false}
      />
      {code === undefined ? null : (
        <>
          <Failure code={code} />
          <Button kind="secondary" onClick={retry}>
            {t.text("action.retry")}
          </Button>
        </>
      )}
      {found.length > 0 ? (
        <ul aria-label={t.text("welcome.zone.results")} className="flex flex-col">
          {found.map(({ zone, name: label, within }) => (
            <li key={zone.id} className="border-b-2 border-line">
              <button
                type="button"
                onClick={() => {
                  setQuery("");
                  props.onChoose(zone);
                }}
                className="flex min-h-13 w-full flex-wrap items-baseline gap-x-2.5 px-2 py-3 text-left"
              >
                <span className="font-bold">{label}</span>
                <span className="text-muted">
                  {within === undefined
                    ? t.text(SCALE[zone.level])
                    : t.text("welcome.zone.within", {
                        scale: t.text(SCALE[zone.level]),
                        place: within,
                      })}
                </span>
              </button>
            </li>
          ))}
        </ul>
      ) : null}
      <p role="status" className="font-bold">
        {query.trim() !== "" && found.length === 0 && zones.length > 0
          ? t.text("welcome.zone.none")
          : props.status}
      </p>
    </>
  );
}

/** Las licencias del mapa piden citar las fuentes donde se usa (ADR-048). */
export function Credits({ credits }: { credits: ZoneCredits | undefined }) {
  const t = useTranslator();
  if (credits === undefined) return null;
  return (
    <section className="border-t-2 border-line pt-4 text-[0.9375rem] text-muted">
      <h2 className="font-bold">{t.text("welcome.zone.sources")}</h2>
      <p>{t.text("welcome.zone.license", { license: credits.license })}</p>
      <ul>
        {credits.sources.map(({ name, license, url }) => (
          <li key={name}>
            <a href={url} target="_blank" rel="noopener noreferrer" className="underline">
              {name}
            </a>{" "}
            ({license})
          </li>
        ))}
      </ul>
    </section>
  );
}
