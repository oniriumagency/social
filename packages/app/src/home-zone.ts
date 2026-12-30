import type { Zone } from "@social/core/zones";

/** La zona fija que eligió la persona (`docs/07` R2). */
export type HomeZone = Pick<Zone, "id" | "level" | "names">;

/** La guarda este dispositivo. No se publica hasta que la persona publique algo. */
export interface HomeZoneStore {
  load(): HomeZone | undefined;
  /** Falla si el navegador no deja guardar. */
  save(zone: HomeZone): void;
}

const KEY = "social.home-zone";

export function browserHomeZone(storage: () => Storage = () => localStorage): HomeZoneStore {
  return {
    load() {
      try {
        const saved: unknown = JSON.parse(storage().getItem(KEY) ?? "null");
        return isHomeZone(saved) ? saved : undefined;
      } catch {
        return undefined;
      }
    },
    save({ id, level, names }) {
      storage().setItem(KEY, JSON.stringify({ id, level, names }));
    },
  };
}

function isHomeZone(value: unknown): value is HomeZone {
  if (typeof value !== "object" || value === null) return false;
  const { id, level, names } = value as Partial<Record<keyof HomeZone, unknown>>;
  return (
    typeof id === "string" &&
    /^z_[0-9a-z]{12}$/.test(id) &&
    typeof level === "number" &&
    Number.isInteger(level) &&
    level >= 0 &&
    level <= 5 &&
    typeof names === "object" &&
    names !== null &&
    Object.values(names).every((name) => typeof name === "string")
  );
}
