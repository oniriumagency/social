/**
 * @social/core: envoltorio TypeScript del núcleo de protocolo compilado a WASM.
 *
 * No contiene lógica de protocolo ni criptografía (I-8): cada función llama al núcleo
 * en Rust (`crates/social-core`) a través de `crates/social-core-wasm`. Así la web
 * valida exactamente igual que los servicios.
 *
 * Antes de usar cualquier función hay que llamar una vez a `initCore`.
 */

import { call } from "./error.ts";
import initWasm, * as wasm from "./generated/social_core.js";

export { CoreError } from "./error.ts";
export { Evidence } from "./evidence.ts";
export {
  AccountSecret,
  createDeviceKey,
  createPasskey,
  devicePublicKey,
  signWithDevice,
  unlockPasskey,
} from "./keys.ts";
export type { DeviceKeyHandle, Draft, Lock, PhraseLanguage } from "./keys.ts";

/** Lo que acepta `initCore`: URL, respuesta de `fetch`, bytes o módulo compilado del `.wasm`. */
export type CoreSource = Parameters<typeof initWasm>[0];

let ready: Promise<void> | undefined;

/**
 * Carga el núcleo WASM. Llamarla varias veces es seguro: tras una carga correcta, las
 * llamadas siguientes no hacen nada y su `source` se ignora. Si la carga falla, la
 * siguiente llamada lo vuelve a intentar.
 */
export function initCore(source?: CoreSource): Promise<void> {
  ready ??= initWasm(source === undefined ? undefined : { module_or_path: source }).then(
    () => undefined,
    (err: unknown) => {
      ready = undefined;
      throw err;
    },
  );
  return ready;
}

/** Versión de la envoltura que implementa el núcleo. */
export function protocolVersion(): number {
  return wasm.protocolVersion();
}

/**
 * Valida tamaño, esquema de la envoltura, identificador y firma (pasos 1 a 4 de
 * `docs/06` §3). Devuelve el evento en JSON canónico o lanza `CoreError`.
 *
 * Usa siempre la cadena devuelta, no la de entrada: una cadena de JavaScript con un
 * sustituto suelto llega al núcleo con U+FFFD en su lugar. Para lo recibido de la red,
 * usa `verifyEnvelopeBytes`.
 */
export function verifyEnvelope(eventJson: string): string {
  return call(() => wasm.verifyEnvelope(eventJson));
}

/**
 * Como `verifyEnvelope`, sobre los bytes exactos recibidos de la red: el núcleo valida
 * lo que llegó, incluido el UTF-8 inválido, que rechaza con `E_JSON_INVALID`.
 */
export function verifyEnvelopeBytes(event: Uint8Array): string {
  return call(() => wasm.verifyEnvelopeBytes(event));
}

/** Identificador hexadecimal de un evento verificado, o lanza `CoreError`. */
export function eventId(eventJson: string): string {
  return call(() => wasm.eventId(eventJson));
}

/** Forma canónica JCS de un JSON del protocolo, o lanza `CoreError`. */
export function canonicalize(json: string): string {
  return call(() => wasm.canonicalize(json));
}

/** Valor al azar y de un solo uso para la política de contenido de una página. */
export function pageNonce(): string {
  return call(() => wasm.pageNonce());
}

/** Códigos de error estables del núcleo. */
export function errorCodes(): string[] {
  return JSON.parse(wasm.errorCodes()) as string[];
}

/** Resultado de ejecutar un archivo de vectores dorados. */
export interface VectorReport {
  passed: number;
  failures: string[];
}

/** Ejecuta un archivo de vectores dorados de `spec/vectors/` con el núcleo WASM. */
export function runVectorSuite(text: string): VectorReport {
  return JSON.parse(wasm.runVectorSuite(text)) as VectorReport;
}
