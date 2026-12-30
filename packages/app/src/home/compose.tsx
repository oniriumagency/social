import type { Zone } from "@social/core/zones";
import { Button, Icon, IconButton, TextArea, useTranslator } from "@social/ui";
import type { ZoneMode } from "@social/ui";
import { useRef, useState } from "react";

import type { ListStatus } from "../list.ts";
import { prepareImage, type PreparedImage } from "../images.ts";
import type { FeedPost } from "../posts.ts";
import { countLetters, type Publisher } from "../publish.ts";
import { codeOf } from "../welcome/errors.ts";
import { Actions, Failure, Notice, Step, useTask } from "../welcome/parts.tsx";
import { firstOpen, ladder } from "../zone-ladder.ts";
import { Credits, SCALE, ZoneSearch, type Catalog } from "../zone-picker.tsx";
import { zoneName } from "../zone-search.ts";
import type { ZoneFinder } from "../zones.ts";

const MAX_LETTERS = 500;
const MAX_PHOTOS = 4;
/** Localidad, o ciudad donde no haya (`docs/07` R4). */
const PRECISION = 4;
/** Una celda del mapa mide unos 350 m. Con un margen mayor que esto, la zona sería otra. */
const MAX_ERROR = 1000;

export interface Photo {
  image: PreparedImage;
  /** Para enseñarla aquí. */
  url: string;
}

export interface Draft {
  text: string;
  photos: readonly Photo[];
  /** Falta mientras no se elija otra: la zona fija. */
  place: { wanted: string; zone: string; mode: ZoneMode } | undefined;
}

export const EMPTY_DRAFT: Draft = { text: "", photos: [], place: undefined };

export function Compose(props: {
  publisher: Publisher;
  finder: ZoneFinder;
  catalog: Catalog;
  /** Zonas abiertas para publicar en ellas (`docs/07` R5). */
  open: ReadonlySet<string>;
  status: ListStatus;
  home: string;
  draft: Draft;
  onDraft: (change: (draft: Draft) => Draft) => void;
  onDone: (post: FeedPost) => void;
  /** Hora actual, en segundos. */
  now: () => number;
}) {
  const t = useTranslator();
  const { catalog, draft, onDraft, open, home, status } = props;
  const { zones } = catalog;
  const task = useTask();
  const photoTask = useTask();
  const placeTask = useTask();
  const [choosing, setChoosing] = useState(false);
  const picker = useRef<HTMLInputElement>(null);
  /** La última zona en vivo, para no saltar junto a un límite (R7). No sale de aquí. */
  const last = useRef<string>(undefined);

  const own = ladder(zones, home);
  const standard = firstOpen(zones, home, open, PRECISION);
  const place = draft.place ?? {
    wanted: own.find(({ level }) => level <= PRECISION)?.id ?? home,
    zone: standard?.id ?? home,
    mode: "home" as const,
  };
  const nameOf = (id: string) => {
    const zone = zones.find((z) => z.id === id);
    return (zone && zoneName(zone, t.locale)) ?? id;
  };
  const letters = countLetters(draft.text);
  const early = status.validFrom > props.now();
  const canAttach = status.level >= 2;
  const ready = letters <= MAX_LETTERS && (letters > 0 || draft.photos.length > 0);
  const busy = task.busy || photoTask.busy || placeTask.busy;

  const choose = (wanted: Zone, mode: ZoneMode) => {
    const zone = firstOpen(zones, wanted.id, open);
    if (zone === undefined) return;
    onDraft((old) => ({ ...old, place: { wanted: wanted.id, zone: zone.id, mode } }));
    setChoosing(false);
    placeTask.clear();
  };
  /** Una zona propia es la fija, las que la contienen o, desde una ciudad, las de dentro. */
  const search = (zone: Zone) => {
    const mine =
      own.some(({ id }) => id === zone.id) ||
      ((own[0]?.level ?? 0) >= 3 && ladder(zones, zone.id).some(({ id }) => id === home));
    choose(zone, mine ? "home" : "remote");
  };
  const locate = () =>
    placeTask.run(async () => {
      const found = await props.finder.find({
        maxError: MAX_ERROR,
        ...(last.current === undefined ? {} : { current: last.current }),
      });
      last.current = found.chosen.id;
      onDraft((old) => ({
        ...old,
        // Un sector sin nombre no está en la lista: se dice solo dónde se publica.
        place: {
          wanted: zones.some(({ id }) => id === found.chosen.id)
            ? found.chosen.id
            : found.public.id,
          zone: found.public.id,
          mode: "live",
        },
      }));
      setChoosing(false);
    });
  const attach = (files: readonly File[]) =>
    photoTask.run(async () => {
      let failed: string | undefined;
      for (const file of files.slice(0, MAX_PHOTOS - draft.photos.length)) {
        try {
          const image = await prepareImage(file);
          const { bytes, type } = image;
          const url = URL.createObjectURL(new Blob([new Uint8Array(bytes)], { type }));
          onDraft((old) => ({ ...old, photos: [...old.photos, { image, url }] }));
        } catch (err) {
          // Las demás sí se añaden.
          failed = codeOf(err);
        }
      }
      if (failed !== undefined) throw Object.assign(new Error(failed), { code: failed });
    });

  return (
    <Step title={t.text("compose.title")}>
      {early ? (
        <Notice>{t.text("compose.from", { when: t.moment(status.validFrom * 1000) })}</Notice>
      ) : null}
      <TextArea
        label={t.text("compose.text")}
        rows={5}
        value={draft.text}
        disabled={task.busy}
        aria-invalid={letters > MAX_LETTERS || undefined}
        hint={
          letters > MAX_LETTERS
            ? t.text("compose.over", { count: letters - MAX_LETTERS })
            : t.text("compose.letters", { count: letters, max: MAX_LETTERS })
        }
        onChange={(event) => {
          const { value } = event.target;
          onDraft((old) => ({ ...old, text: value }));
        }}
      />
      {canAttach ? (
        <section className="flex flex-col gap-3">
          {draft.photos.length === 0 ? null : (
            <ul aria-label={t.text("compose.photos")} className="grid grid-cols-2 gap-2">
              {draft.photos.map(({ url }, at) => {
                const number = at + 1;
                return (
                  <li key={url} className="relative">
                    <img
                      src={url}
                      alt={t.text("post.photo", { number, total: draft.photos.length })}
                      className="aspect-square w-full rounded-2xl object-cover"
                    />
                    <span className="absolute top-1.5 right-1.5 rounded-full bg-ground">
                      <IconButton
                        icon="close"
                        label={t.text("compose.removePhoto", { number })}
                        disabled={task.busy}
                        onClick={() => {
                          URL.revokeObjectURL(url);
                          onDraft((old) => ({
                            ...old,
                            photos: old.photos.filter((photo) => photo.url !== url),
                          }));
                        }}
                      />
                    </span>
                  </li>
                );
              })}
            </ul>
          )}
          <input
            ref={picker}
            type="file"
            accept="image/*"
            multiple
            hidden
            onChange={(event) => {
              attach([...(event.target.files ?? [])]);
              event.target.value = "";
            }}
          />
          <Button
            kind="secondary"
            disabled={busy || draft.photos.length >= MAX_PHOTOS}
            onClick={() => picker.current?.click()}
          >
            <span className="inline-flex items-center gap-2">
              <Icon name="photo" />
              {t.text(photoTask.busy ? "compose.preparing" : "compose.attach")}
            </span>
          </Button>
          <Failure code={photoTask.code} />
        </section>
      ) : null}
      <section className="flex flex-col gap-3 border-t-2 border-line pt-4">
        <p>{t.text("compose.place", { zone: nameOf(place.zone) })}</p>
        {place.zone === place.wanted ? null : (
          <p className="text-muted">
            {t.text("compose.fewPeople", {
              wanted: nameOf(place.wanted),
              zone: nameOf(place.zone),
            })}
          </p>
        )}
        {place.mode === "remote" ? <p>{t.text("compose.remote")}</p> : null}
        <Button
          kind="quiet"
          aria-expanded={choosing}
          disabled={task.busy}
          onClick={() => setChoosing(!choosing)}
        >
          {t.text("compose.change")}
        </Button>
        {choosing ? (
          <>
            <ul aria-label={t.text("compose.yours")} className="flex flex-col">
              {own
                .filter(({ id, level }) => level === 0 || open.has(id))
                .map((zone) => (
                  <li key={zone.id} className="border-b-2 border-line">
                    <button
                      type="button"
                      onClick={() => choose(zone, "home")}
                      className="flex min-h-13 w-full flex-wrap items-baseline gap-x-2.5 px-2 py-3 text-left"
                    >
                      <span className="font-bold">{nameOf(zone.id)}</span>
                      <span className="text-muted">{t.text(SCALE[zone.level])}</span>
                    </button>
                  </li>
                ))}
            </ul>
            <Button kind="secondary" disabled={busy} onClick={locate}>
              {t.text("compose.locate")}
            </Button>
            <p className="text-muted">{t.text("compose.locateHint")}</p>
            <Failure code={placeTask.code} />
            <ZoneSearch catalog={catalog} onChoose={search} />
            <Credits credits={catalog.credits} />
          </>
        ) : null}
      </section>
      <Failure code={task.code} />
      <Actions>
        <Button
          disabled={busy || early || !ready}
          onClick={() =>
            task.run(async () => {
              const post = await props.publisher.publish({
                text: draft.text,
                lang: t.locale,
                zone: { id: place.zone, mode: place.mode },
                images: draft.photos.map(({ image }) => image),
              });
              for (const { url } of draft.photos) URL.revokeObjectURL(url);
              props.onDone(post);
            })
          }
        >
          {t.text(task.busy ? "compose.sending" : "nav.post")}
        </Button>
      </Actions>
    </Step>
  );
}
