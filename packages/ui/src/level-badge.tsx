import { hexagon } from "./hexagon.ts";
import { useTranslator } from "./i18n.tsx";

export type Level = 1 | 2 | 3;

const HEXAGON = hexagon(6.5, 7, 5.6);

/** Nivel de confianza, en hexágonos. Solo el nivel: nunca con qué método se llegó (I-5). */
export function LevelBadge({ level }: { level: Level }) {
  const t = useTranslator();
  return (
    <span
      role="img"
      aria-label={t.text("level.badge", { level })}
      className="inline-flex flex-none gap-0.5"
    >
      {[1, 2, 3].map((step) => (
        <svg key={step} aria-hidden="true" width="13" height="14" viewBox="0 0 13 14">
          <path
            d={HEXAGON}
            fill={step <= level ? "currentColor" : "none"}
            stroke="currentColor"
            strokeWidth="1.4"
          />
        </svg>
      ))}
    </span>
  );
}
