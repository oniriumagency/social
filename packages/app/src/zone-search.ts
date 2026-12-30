import type { Zone } from "@social/core/zones";

export interface FoundZone {
  zone: Zone;
  name: string;
  /** La zona que la contiene, para distinguir dos barrios que se llaman igual. */
  within: string | undefined;
}

/** El nombre en ese idioma o en el que haya. Los sectores sin mapa no tienen. */
export function zoneName({ names }: Pick<Zone, "names">, locale: string): string | undefined {
  return names[locale] ?? names["es"] ?? Object.values(names)[0];
}

const fold = (text: string) => text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().trim();

/** Zonas cuyo nombre contiene `query`, sin contar tildes ni mayúsculas. Las mejores, primero. */
export function searchZones(
  zones: readonly Zone[],
  query: string,
  locale: string,
  limit = 8,
): FoundZone[] {
  const wanted = fold(query);
  if (wanted === "") return [];
  const found: { rank: number; zone: Zone; name: string }[] = [];
  for (const zone of zones) {
    // Vale el nombre en cualquier idioma: «Germany» encuentra Alemania.
    const ranks = Object.values(zone.names).map((name) => rank(fold(name), wanted));
    const best = Math.min(...ranks);
    const name = zoneName(zone, locale);
    if (best < Infinity && name !== undefined) found.push({ rank: best, zone, name });
  }
  found.sort(
    (a, b) =>
      a.rank - b.rank || a.zone.level - b.zone.level || a.name.localeCompare(b.name, locale),
  );
  return found.slice(0, limit).map(({ zone, name }) => {
    const parent = zones.find((other) => other.id === zone.parent);
    return { zone, name, within: parent && zoneName(parent, locale) };
  });
}

/** 0 si es igual, 1 si empieza así, 2 si empieza así otra palabra, 3 si está dentro. */
function rank(name: string, wanted: string): number {
  if (name === wanted) return 0;
  if (name.startsWith(wanted)) return 1;
  if (name.includes(` ${wanted}`)) return 2;
  return name.includes(wanted) ? 3 : Infinity;
}
