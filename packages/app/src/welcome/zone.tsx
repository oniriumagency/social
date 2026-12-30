import type { Zone } from "@social/core/zones";
import { Button, useTranslator } from "@social/ui";
import { useState } from "react";

import type { HomeZoneStore } from "../home-zone.ts";
import { Credits, useCatalog, ZoneSearch } from "../zone-picker.tsx";
import { zoneName } from "../zone-search.ts";
import type { ZoneFinder } from "../zones.ts";
import { Actions, Failure, Notice, Step, useTask } from "./parts.tsx";

/** Elegir la zona fija, por nombre o con una sugerencia que se calcula aquí. */
export function ChooseZone(props: {
  zones: ZoneFinder;
  homeZone: HomeZoneStore;
  onDone: () => Promise<void>;
}) {
  const t = useTranslator();
  const { zones } = props;
  const task = useTask();
  const catalog = useCatalog(zones);
  const [chosen, setChosen] = useState<Zone>();
  const [unmapped, setUnmapped] = useState(false);

  const name = chosen && zoneName(chosen, t.locale);
  const choose = (zone: Zone) => {
    setChosen(zone);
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
      <ZoneSearch
        catalog={catalog}
        onChoose={choose}
        status={
          unmapped
            ? t.text("welcome.zone.unmapped")
            : name === undefined
              ? undefined
              : t.text("welcome.zone.chosen", { zone: name })
        }
      />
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
      <Credits credits={catalog.credits} />
    </Step>
  );
}
