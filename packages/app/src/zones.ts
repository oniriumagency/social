import { initCore } from "@social/core";
import { ZoneAtlas, locateDevice } from "@social/core/zones";
import type { ResolvedZone, Zone, ZoneCredits, ZoneLevel } from "@social/core/zones";

import { createHttp } from "./http.ts";

/** Localidad, o ciudad donde no haya localidades (`docs/07` R4). */
const DEFAULT_PRECISION: ZoneLevel = 4;
const DEFAULT_TIMEOUT_MS = 60_000;
/** El paquete más grande de hoy pesa 240 KB. */
const MAX_PACK_BYTES = 8 * 1024 * 1024;

export interface ZoneFinderOptions {
  /** De dónde se bajan los archivos del catálogo. En la web, de ella misma. */
  baseUrl: string;
  /**
   * Zonas abiertas para publicar en ellas (`docs/07` R5): `GatewayClient.openZones`. Tiene que
   * pedirlas todas a la vez: preguntar por una sola diría cuál es la de esta persona.
   */
  crowded: (signal?: AbortSignal) => Promise<readonly string[]>;
  timeoutMs?: number;
}

export interface FindOptions {
  /** Por defecto, localidad. */
  precision?: ZoneLevel;
  /** `chosen.id` de la última vez, para no saltar de zona junto a un límite. */
  current?: string;
  /** Margen de error que se acepta, en metros. Por defecto, cualquiera. */
  maxError?: number;
  signal?: AbortSignal;
}

export interface ZoneFinder {
  /**
   * Pide la ubicación y dice en qué zona cae. La ubicación no sale del dispositivo ni se
   * guarda: lo único que ve la pasarela es qué paquete de zonas se descarga, que cubre un
   * área metropolitana.
   */
  find(options?: FindOptions): Promise<ResolvedZone>;
  /**
   * Todas las zonas, para elegir a mano. Se bajan enteras y se busca en el dispositivo:
   * preguntar por un nombre diría al servidor qué zona le interesa a la persona.
   */
  list(signal?: AbortSignal): Promise<readonly Zone[]>;
  /** Las fuentes del mapa, que hay que citar donde se elige la zona. */
  credits(): Promise<ZoneCredits>;
}

export function createZoneFinder(options: ZoneFinderOptions): ZoneFinder {
  const { call } = createHttp({
    baseUrl: options.baseUrl,
    timeoutMs: options.timeoutMs ?? DEFAULT_TIMEOUT_MS,
    maxResponseBytes: MAX_PACK_BYTES,
  });
  let atlas: ZoneAtlas | undefined;
  let all: readonly Zone[] | undefined;

  async function opened(): Promise<ZoneAtlas> {
    await initCore();
    return (atlas ??= new ZoneAtlas());
  }
  async function download(zones: ZoneAtlas, name: string, signal?: AbortSignal) {
    return (await call(`/v1/zones/packs/${String(zones.catalog)}/${name}`, {}, signal)).bytes;
  }

  return {
    async list(signal) {
      const zones = await opened();
      return (all ??= zones.list(await download(zones, zones.listFile, signal)));
    },

    credits: async () => (await opened()).credits(),

    async find({ precision = DEFAULT_PRECISION, current, maxError, signal } = {}) {
      const zones = await opened();
      const here = await locateDevice(maxError);
      try {
        signal?.throwIfAborted();
        const pack = zones.missing(here);
        if (pack !== undefined) zones.add(pack, await download(zones, pack, signal));
        const crowded = await options.crowded(signal);
        return zones.resolve(here, { precision, current, crowded });
      } finally {
        here.free();
      }
    },
  };
}
