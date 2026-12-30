/**
 * La zona de la persona (`docs/07` §4). La ubicación la pide el núcleo al navegador y no sale
 * de su memoria: aquí no hay coordenadas, solo un asa que no se puede leer (I-2). Antes hay
 * que llamar a `initCore`.
 */

import { call, callAsync } from "./error.ts";
import * as wasm from "./generated/social_core.js";

/** 0 global, 1 continente, 2 país, 3 ciudad, 4 localidad, 5 barrio. */
export type ZoneLevel = 0 | 1 | 2 | 3 | 4 | 5;

export interface Zone {
  id: string;
  level: ZoneLevel;
  parent?: string;
  /** Nombre por idioma. Vacío en los sectores de donde aún no hay mapa. */
  names: Readonly<Record<string, string>>;
  country?: string;
  /** Un límite real, un sector de respaldo o una tabla fija. */
  source: "admin" | "h3" | "fixed";
}

/** De dónde salen los datos del mapa. Hay que citarlo donde se elige la zona (ADR-048). */
export interface ZoneCredits {
  /** Licencia del catálogo, con su identificador SPDX. */
  license: string;
  sources: readonly { name: string; license: string; url: string; version: string }[];
}

export interface ResolvedZone {
  /**
   * La zona a la precisión pedida. Puede tener muy poca gente: no se publica ni se manda a
   * ningún servidor. Es la que se da como `current` la próxima vez.
   */
  chosen: Zone;
  /** La que se puede publicar: `chosen` o la primera de más arriba con gente suficiente. */
  public: Zone;
}

/** Dónde está el dispositivo. Quien lo pide llama a `free()` en cuanto termina. */
export type Whereabouts = Pick<wasm.Whereabouts, "free">;

export interface ResolveRequest {
  /** Lo más preciso que se quiere. Si ahí no hay zona de ese nivel, se usa la siguiente. */
  precision: ZoneLevel;
  /** `chosen.id` de la última vez, si se está siguiendo a la persona. */
  current?: string | undefined;
  /** Zonas que llegan al umbral de gente. Las que falten se tratan como de poca gente. */
  crowded: readonly string[];
}

/**
 * Pide la ubicación una vez. Falla con `E_ZONES_LOCATION_DENIED`,
 * `E_ZONES_LOCATION_UNAVAILABLE` o, si el margen de error pasa de `maxError` metros,
 * `E_ZONES_LOCATION_UNCERTAIN`.
 */
export function locateDevice(maxError?: number): Promise<Whereabouts> {
  return callAsync(() => wasm.locateDevice(maxError));
}

/** El catálogo de este programa, con los paquetes que se hayan descargado. */
export class ZoneAtlas {
  readonly #inner = call(() => new wasm.ZoneAtlas());

  get catalog(): number {
    return this.#inner.catalog();
  }

  /** Archivo con la lista de todas las zonas, para elegir a mano. */
  get listFile(): string {
    return this.#inner.listFile();
  }

  /** Lee la lista. Falla con `E_ZONES_FILE` si el archivo no es el que publica Social. */
  list(bytes: Uint8Array): Zone[] {
    return JSON.parse(call(() => this.#inner.list(bytes))) as Zone[];
  }

  credits(): ZoneCredits {
    return JSON.parse(call(() => this.#inner.credits())) as ZoneCredits;
  }

  /** Archivo que hay que descargar para resolver `here`, si falta alguno. */
  missing(here: Whereabouts): string | undefined {
    return call(() => this.#inner.missing(here as wasm.Whereabouts));
  }

  /** Falla con `E_ZONES_FILE` si el archivo no es el que publica Social. */
  add(name: string, bytes: Uint8Array): void {
    call(() => {
      this.#inner.add(name, bytes);
    });
  }

  resolve(here: Whereabouts, { precision, current, crowded }: ResolveRequest): ResolvedZone {
    const found = call(() =>
      this.#inner.resolve(here as wasm.Whereabouts, precision, current, [...crowded]),
    );
    return JSON.parse(found) as ResolvedZone;
  }
}
