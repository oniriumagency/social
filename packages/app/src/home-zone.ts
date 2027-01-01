import type { Zone } from "@social/core/zones";

import { KeyringError } from "./errors.ts";

/** La zona fija que eligió la persona (`docs/07` R2). */
export type HomeZone = Pick<Zone, "id" | "level" | "names">;

/** La guarda este dispositivo. No se publica hasta que la persona publique algo. */
export interface HomeZoneStore {
  load(): HomeZone | undefined;
  /** Falla si el navegador no deja guardar. */
  save(zone: HomeZone): void;
  /** Cuándo se puede volver a cambiar, en segundos. Nada si ya se puede. */
  nextChange(now: number): number | undefined;
  /** Cambia la que había. Falla si todavía no se puede. */
  change(zone: HomeZone, now: number): void;
}

/** Una vez cada 7 días (`docs/07` §5). */
const CHANGE_SECONDS = 7 * 24 * 60 * 60;

const KEY = "social.home-zone";

export function browserHomeZone(storage: () => Storage = () => localStorage): HomeZoneStore {
  function read(): (HomeZone & { changedAt?: unknown }) | undefined {
    try {
      const saved: unknown = JSON.parse(storage().getItem(KEY) ?? "null");
      return isHomeZone(saved) ? saved : undefined;
    } catch {
      return undefined;
    }
  }
  function write({ id, level, names }: HomeZone, changedAt?: number) {
    try {
      storage().setItem(KEY, JSON.stringify({ id, level, names, changedAt }));
    } catch (err) {
      throw new KeyringError("E_KEYS_STORAGE", err);
    }
  }
  function nextChange(now: number): number | undefined {
    const at = read()?.changedAt;
    // Una hora futura es de cuando el reloj estaba mal: no puede dejar a nadie sin cambiarla.
    if (typeof at !== "number" || at > now || at + CHANGE_SECONDS <= now) return undefined;
    return at + CHANGE_SECONDS;
  }
  return {
    load() {
      const saved = read();
      return saved && { id: saved.id, level: saved.level, names: saved.names };
    },
    save(zone) {
      write(zone);
    },
    nextChange,
    change(zone, now) {
      // Elegir la misma no gasta el cambio.
      if (read()?.id === zone.id) return;
      if (nextChange(now) !== undefined) throw new KeyringError("E_ZONE_CHANGE_LIMIT");
      write(zone, now);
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
