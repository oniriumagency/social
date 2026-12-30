import type { MessageKey } from "@social/i18n";
import { useId, type ReactNode, type Ref } from "react";

import { hexagon } from "./hexagon.ts";
import { useTranslator } from "./i18n.tsx";

/** Las seis escalas de `docs/07` §3, de la más pequeña a la más grande. */
export const SCALES = [
  "neighborhood",
  "locality",
  "city",
  "country",
  "continent",
  "global",
] as const;
export type Scale = (typeof SCALES)[number];

const WIDTH = 1200;
const HEIGHT = 190;
const RADIUS = 21;

/** El dibujo del fondo, un trazo por tono. Es siempre el mismo: no muestra dónde está nadie. */
function drawMap() {
  const tones = { plain: "", alt: "", near: "", mark: "" };
  const dx = RADIUS * Math.sqrt(3);
  const dy = RADIUS * 1.5;
  const centre = { x: dx * Math.round(WIDTH / 2 / dx), y: dy * 2 };
  for (let row = 0; row * dy < HEIGHT + RADIUS; row++) {
    for (let column = 0; column * dx < WIDTH + dx; column++) {
      const x = column * dx + (row % 2 ? dx / 2 : 0);
      const y = row * dy;
      const across = (x - centre.x) * 0.9 + (y - centre.y) * 0.25;
      const distance = Math.hypot(across, y - centre.y);
      const tone =
        distance < RADIUS * 0.95
          ? "mark"
          : distance < RADIUS * 3.1
            ? "near"
            : (column * 7 + row * 5) % 9 < 2
              ? "alt"
              : "plain";
      tones[tone] += hexagon(x, y, RADIUS - 1.5);
    }
  }
  return tones;
}

const MAP = drawMap();

function HexMap() {
  return (
    <svg
      aria-hidden="true"
      className="absolute inset-x-0 top-0 h-47.5 w-full"
      viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
      preserveAspectRatio="xMidYMin slice"
    >
      <path d={MAP.plain} className="fill-map" />
      <path d={MAP.alt} className="fill-map-alt" />
      <path d={MAP.near} className="fill-map-near" />
      <path d={MAP.mark} className="fill-mark" />
    </svg>
  );
}

export function ScaleSelector(props: {
  scale: Scale;
  /** Las que hay. No todas las zonas tienen barrio o localidad. */
  scales?: readonly Scale[];
  onChange: (scale: Scale) => void;
}) {
  const t = useTranslator();
  const name = useId();
  return (
    <div
      role="radiogroup"
      aria-label={t.text("scale.label")}
      className="flex gap-1.5 overflow-x-auto px-2 [scrollbar-width:none]"
    >
      {(props.scales ?? SCALES).map((scale) => (
        <label
          key={scale}
          className="relative flex h-11 flex-none items-center border-b-4 border-transparent px-2 font-medium text-muted has-checked:border-mark has-checked:font-bold has-checked:text-ink has-focus-visible:rounded-md has-focus-visible:outline-3 has-focus-visible:-outline-offset-3 has-focus-visible:outline-ink"
        >
          <input
            type="radio"
            name={name}
            checked={scale === props.scale}
            onChange={() => props.onChange(scale)}
            className="absolute inset-0 size-full cursor-pointer opacity-0"
          />
          {t.text(`scale.${scale}` satisfies MessageKey)}
        </label>
      ))}
    </div>
  );
}

/** Cabecera del inicio: de qué zona se habla y a qué escala. */
export function ZoneHeader(props: {
  /** Nombre de la zona, del catálogo. */
  zone: string;
  scale: Scale;
  scales?: readonly Scale[];
  onScaleChange: (scale: Scale) => void;
  /** Para llevar el foco al llegar a la pantalla. */
  heading?: Ref<HTMLHeadingElement>;
  /** Lo que va debajo de las escalas. */
  children?: ReactNode;
}) {
  const t = useTranslator();
  return (
    <header className="relative px-4 pt-35">
      <HexMap />
      <div className="relative mx-auto max-w-150 overflow-hidden rounded-3xl rounded-bl-lg bg-ground pt-3.5 pb-1 shadow-lg">
        <h1
          ref={props.heading}
          tabIndex={-1}
          className="px-4 outline-none text-[1.75rem] leading-tight font-bold break-words"
        >
          {t.text("zone.talkingIn", { zone: props.zone })}
        </h1>
        <ScaleSelector
          scale={props.scale}
          scales={props.scales ?? SCALES}
          onChange={props.onScaleChange}
        />
        {props.children}
      </div>
    </header>
  );
}
