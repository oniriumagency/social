import { CoreError, initCore, verifyEnvelopeBytes } from "@social/core";

import { invalidResponse } from "./errors.ts";

declare const verified: unique symbol;

/**
 * Evento recibido con el identificador y la firma ya comprobados por el núcleo. Solo lo
 * crea `receiveEvent`, así que nada sin comprobar puede llegar a la interfaz.
 *
 * No dice que el firmante tuviera permiso de la cuenta ni qué nivel tenía (pasos 5 y 6 de
 * `docs/06` §3), ni que `content` cumpla el esquema de su tipo. Eso lo comprueba el cliente en
 * todo lo que trae comprobantes: el feed, las conversaciones, las cuentas y sus perfiles.
 */
export interface SignedEvent {
  readonly [verified]: true;
  readonly v: 1;
  readonly id: string;
  readonly account: string;
  readonly signer: string;
  readonly created_at: number;
  readonly kind: string;
  readonly tags: readonly (readonly [string, string])[];
  readonly content: Readonly<Record<string, unknown>>;
  readonly sig: string;
}

/** Comprueba los bytes exactos que llegaron de la red. */
export async function receiveEvent(bytes: Uint8Array): Promise<SignedEvent> {
  await initCore();
  try {
    // El núcleo ya comprobó la forma de la envoltura.
    return JSON.parse(verifyEnvelopeBytes(bytes)) as SignedEvent;
  } catch (err) {
    throw err instanceof CoreError ? invalidResponse(err) : err;
  }
}
