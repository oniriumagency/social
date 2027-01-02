import * as wasm from "./generated/social_core.js";
import { call } from "./error.ts";

/**
 * Comprobantes de quién firma unos eventos y con qué nivel (ADR-065), en la memoria del núcleo.
 * Quien los crea llama a `free()` al terminar. Antes hay que llamar a `initCore`.
 */
export class Evidence {
  readonly #inner: wasm.Evidence;

  /** `witnesses` son las llaves públicas de los testigos que trae la app. */
  constructor(witnesses: readonly string[]) {
    this.#inner = call(() => new wasm.Evidence([...witnesses]));
  }

  /** Añade un `device.grant`, en los bytes exactos que llegaron. Lanza `CoreError` si no vale. */
  addGrant(event: Uint8Array): void {
    call(() => {
      this.#inner.addGrant(event);
    });
  }

  /** Añade una entrada de la lista. Lanza `CoreError` si los testigos no la confirmaron. */
  addEntry(entry: Uint8Array): void {
    call(() => {
      this.#inner.addEntry(entry);
    });
  }

  /** Valida un evento por completo (`docs/06` §3, pasos 1 a 6) o lanza `CoreError`. */
  check(event: Uint8Array): void {
    call(() => {
      this.#inner.check(event);
    });
  }

  /** El nivel que demuestran para una cuenta en un instante, en segundos. */
  level(account: string, at: number): 1 | 2 | 3 | undefined {
    return call(() => this.#inner.level(account, at)) as 1 | 2 | 3 | undefined;
  }

  free(): void {
    this.#inner.free();
  }
}
