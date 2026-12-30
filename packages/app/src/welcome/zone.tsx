import type { Zone, ZoneCredits, ZoneLevel } from "@social/core/zones";
import type { MessageKey } from "@social/i18n";
import { Button, TextField, useTranslator } from "@social/ui";
import { useEffect, useState } from "react";

import type { HomeZoneStore } from "../home-zone.ts";
import { searchZones, zoneName } from "../zone-search.ts";
import type { ZoneFinder } from "../zones.ts";
import { codeOf } from "./errors.ts";
import { Actions, Failure, Notice, Step, useTask } from "./parts.tsx";

const SCALE: Readonly<Record<ZoneLevel, MessageKey>> = {
  0: "scale.global",
  1: "scale.continent",
  2: "scale.country",
  3: "scale.city",
  4: "scale.locality",
  5: "scale.neighborhood",
};

/** Elegir la zona fija, por nombre o con una sugerencia que se calcula aquí. */
export function ChooseZone(props: {
  zones: ZoneFinder;
  homeZone: HomeZoneStore;
  onDone: () => Promise<void>;
}) {
  const t = useTranslator();
  const { zones } = props;
  const task = useTask();
  const [all, setAll] = useState<readonly Zone[]>([]);
  const [credits, setCredits] = useState<ZoneCredits>();
  const [listCode, setListCode] = useState<string>();
  const [attempt, setAttempt] = useState(0);
  const [query, setQuery] = useState("");
  const [chosen, setChosen] = useState<Zone>();
  const [unmapped, setUnmapped] = useState(false);

  useEffect(() => {
    const stop = new AbortController();
    const load = async () => {
      setCredits(await zones.credits());
      setAll(await zones.list(stop.signal));
      setListCode(undefined);
    };
    load().catch((err: unknown) => {
      if (!stop.signal.aborted) setListCode(codeOf(err));
    });
    return () => {
      stop.abort();
    };
  }, [zones, attempt]);

  const name = chosen && zoneName(chosen, t.locale);
  const found = searchZones(all, query, t.locale);
  const choose = (zone: Zone) => {
    setChosen(zone);
    setQuery("");
    setUnmapped(false);
    task.clear();
  };

  return (
    <Step title={t.text("welcome.zone.title")}>
      <p>{t.text("welcome.zone.body")}</p>
      <Notice>{t.text("welcome.zone.privacy")}</Notice>
      <Button
        kind="secondary"
        disabled={task.busy}
        onClick={() =>
          task.run(async () => {
            // Todavía no se publica nada: vale la que es, aunque tenga poca gente.
            const { chosen: zone } = await zones.find();
            if (zoneName(zone, t.locale) === undefined) {
              setChosen(undefined);
              setUnmapped(true);
            } else choose(zone);
          })
        }
      >
        {t.text("welcome.zone.suggest")}
      </Button>
      <Failure code={task.code} />
      <TextField
        type="search"
        label={t.text("welcome.zone.search")}
        value={query}
        onChange={(event) => setQuery(event.target.value)}
        autoComplete="off"
        spellCheck={false}
      />
      {listCode === undefined ? null : (
        <>
          <Failure code={listCode} />
          <Button kind="secondary" onClick={() => setAttempt(attempt + 1)}>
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
                onClick={() => choose(zone)}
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
        {query.trim() !== "" && found.length === 0 && all.length > 0
          ? t.text("welcome.zone.none")
          : unmapped
            ? t.text("welcome.zone.unmapped")
            : name === undefined
              ? null
              : t.text("welcome.zone.chosen", { zone: name })}
      </p>
      {chosen === undefined || name === undefined ? null : (
        <Actions>
          <Button
            disabled={task.busy}
            onClick={() =>
              task.run(async () => {
                props.homeZone.save(chosen);
                await props.onDone();
              })
            }
          >
            {t.text("welcome.zone.use", { zone: name })}
          </Button>
        </Actions>
      )}
      {credits === undefined ? null : <Credits credits={credits} />}
    </Step>
  );
}

/** Las licencias del mapa piden citar las fuentes donde se usa (ADR-048). */
function Credits({ credits }: { credits: ZoneCredits }) {
  const t = useTranslator();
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
