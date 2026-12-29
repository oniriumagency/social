import { initCore } from "@social/core";
import { ZoneAtlas, locateDevice } from "@social/core/zones";
import type { ResolvedZone, ZoneLevel } from "@social/core/zones";

import { createHttp } from "./http.ts";

/** Localidad, o ciudad donde no haya localidades (`docs/07` R4). */
const DEFAULT_PRECISION: ZoneLevel = 4;
const DEFAULT_TIMEOUT_MS = 60_000;
/** El paquete más grande de hoy pesa 240 KB. */
const MAX_PACK_BYTES = 8 * 1024 * 1024;

export interface ZoneFinderOptions {
  /** Dirección de la pasarela. */
  baseUrl: string;
  /**
   * Zonas con gente suficiente para publicar en ellas. Tiene que pedirlas todas a la vez, o
   * las de toda la región: preguntar por una sola diría cuál es la de esta persona.
   */
  crowded: (signal?: AbortSignal) => Promise<readonly string[]>;
  timeoutMs?: number;
}

export interface FindOptions {
  /** Por defecto, localidad. */
  precision?: ZoneLevel;
  /** `chosen.id` de la última vez, para no saltar de zona junto a un límite. */
  current?: string;
  signal?: AbortSignal;
}

export interface ZoneFinder {
  /**
   * Pide la ubicación y dice en qué zona cae. La ubicación no sale del dispositivo ni se
   * guarda: lo único que ve la pasarela es qué paquete de zonas se descarga, que cubre un
   * área metropolitana.
   */
  find(options?: FindOptions): Promise<ResolvedZone>;
}

export function createZoneFinder(options: ZoneFinderOptions): ZoneFinder {
  const { call } = createHttp({
    baseUrl: options.baseUrl,
    timeoutMs: options.timeoutMs ?? DEFAULT_TIMEOUT_MS,
    maxResponseBytes: MAX_PACK_BYTES,
  });
  let atlas: ZoneAtlas | undefined;

  return {
    async find({ precision = DEFAULT_PRECISION, current, signal } = {}) {
      await initCore();
      const zones = (atlas ??= new ZoneAtlas());
      const here = await locateDevice();
      try {
        signal?.throwIfAborted();
        const pack = zones.missing(here);
        if (pack !== undefined) {
          const path = `/v1/zones/packs/${String(zones.catalog)}/${pack}`;
          zones.add(pack, (await call(path, {}, signal)).bytes);
        }
        const crowded = await options.crowded(signal);
        return zones.resolve(here, { precision, current, crowded });
      } finally {
        here.free();
      }
    },
  };
}
