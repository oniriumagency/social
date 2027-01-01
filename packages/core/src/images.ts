/**
 * Imágenes sin metadatos (`docs/06` §7). Quien las limpia y las comprueba es el núcleo, el
 * mismo que usa la pasarela (I-7). Antes hay que llamar a `initCore`.
 */

import { call } from "./error.ts";
import * as wasm from "./generated/social_core.js";

export interface CleanImage {
  /** El archivo, sin metadatos. */
  bytes: Uint8Array<ArrayBuffer>;
  /** Tipo MIME real. */
  type: string;
  width: number;
  height: number;
  /** Falso si lo quitado decía cómo girarla o qué colores usar: hay que dibujarla de nuevo. */
  faithful: boolean;
  /** Cumple los límites de publicación. */
  fits: boolean;
  /** Lo que lleva la publicación en `media`. */
  cid: string;
  /** El `nonce` del permiso para subirla. */
  digest: string;
}

/** Quita los metadatos. Falla con `E_MEDIA_FORMAT` o `E_MEDIA_CORRUPT`. */
export function cleanImage(bytes: Uint8Array): CleanImage {
  const image = call(() => new wasm.CleanImage(bytes));
  try {
    const { type, width, height, faithful, fits, cid, digest } = image;
    return {
      bytes: new Uint8Array(image.bytes),
      type,
      width,
      height,
      faithful,
      fits,
      cid,
      digest,
    };
  } finally {
    image.free();
  }
}

/** Comprueba que lo recibido es la imagen de ese `cid` y no lleva metadatos. Da su tipo. */
export function checkImage(bytes: Uint8Array, cid: string): string {
  return call(() => wasm.checkImage(bytes, cid));
}

/** La huella que dice un `cid`, en hexadecimal: el `target` para bloquear esa imagen. */
export function imageDigest(cid: string): string {
  return call(() => wasm.imageDigest(cid));
}
