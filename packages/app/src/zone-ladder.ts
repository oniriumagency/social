import type { Zone } from "@social/core/zones";

/** Con qué precisión se publica si no se elige otra: localidad, o ciudad donde no haya (R4). */
export const PRECISION = 4;

/** Una zona y todas las que la contienen, de la más pequeña a la global. */
export function ladder(zones: readonly Zone[], id: string): Zone[] {
  const steps: Zone[] = [];
  let next: string | undefined = id;
  while (next !== undefined) {
    const zone = zones.find((z) => z.id === next);
    if (zone === undefined || steps.includes(zone)) break;
    steps.push(zone);
    next = zone.parent;
  }
  return steps;
}

/** `id` es `outer` o está dentro. */
export function isInside(zones: readonly Zone[], id: string, outer: string): boolean {
  // También si es de un mapa más nuevo y aquí no se conoce.
  return id === outer || ladder(zones, id).some((zone) => zone.id === outer);
}

/**
 * La primera zona abierta desde `id` hacia arriba, sin pasar de `precision` (`docs/07` R4 y
 * R5). La global lo está siempre.
 */
export function firstOpen(
  zones: readonly Zone[],
  id: string,
  open: ReadonlySet<string>,
  precision = 5,
): Zone | undefined {
  return ladder(zones, id).find(
    ({ id: step, level }) => level === 0 || (level <= precision && open.has(step)),
  );
}
