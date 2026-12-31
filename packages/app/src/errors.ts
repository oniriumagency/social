import type { components } from "./generated/gateway.ts";

/** Códigos que pone el cliente cuando no hay una respuesta que se pueda creer. */
type ClientCode =
  /** No hubo conexión. */
  | "E_NETWORK"
  /** Tardó demasiado. */
  | "E_TIMEOUT"
  /** La respuesta no es lo que promete la API, o trae un evento que no se verifica. */
  | "E_RESPONSE_INVALID";

/** Código estable. Una pasarela más nueva puede mandar alguno que este cliente no conoce. */
export type GatewayCode =
  components["schemas"]["ErrorCode"] | ClientCode | (string & Record<never, never>);

/**
 * Error al hablar con la pasarela o con la entrada del nodo. No lleva el mensaje del servidor: la interfaz pone el
 * suyo según `code`.
 */
export class GatewayError extends Error {
  readonly code: GatewayCode;
  /** Vale la pena repetir la misma petición. */
  readonly retryable: boolean;

  constructor(code: GatewayCode, retryable: boolean, cause?: unknown) {
    super(code, cause === undefined ? undefined : { cause });
    this.name = "GatewayError";
    this.code = code;
    this.retryable = retryable;
  }
}

export function invalidResponse(cause?: unknown): GatewayError {
  return new GatewayError("E_RESPONSE_INVALID", false, cause);
}

/** Lo que puede ir mal con las llaves de este navegador, además de los códigos del núcleo. */
export type KeyringCode =
  /** Este navegador no tiene ninguna cuenta. */
  | "E_KEYS_MISSING"
  /** Ya tiene una. Antes de poner otra hay que olvidarla. */
  | "E_KEYS_EXIST"
  /** La persona aún no ha demostrado que copió su frase. */
  | "E_KEYS_PHRASE_UNCONFIRMED"
  /** La frase es correcta, pero de otra cuenta. */
  | "E_KEYS_OTHER_ACCOUNT"
  /** No hay copia cifrada: hace falta la frase. */
  | "E_KEYS_PHRASE_NEEDED"
  /** El navegador no deja guardar, por ejemplo en modo privado. */
  | "E_KEYS_STORAGE"
  | "E_ZONE_CHANGE_LIMIT"
  /** La lista todavía no tiene gente suficiente para que nadie destaque. */
  | "E_LIST_EMPTY"
  /** Ya gastó las 10 invitaciones de estos 30 días. */
  | "E_INVITE_LIMIT"
  /** No se sabe si llegó la inscripción: `Invitations.retry` la vuelve a enviar. */
  | "E_ENROLL_PENDING";

export class KeyringError extends Error {
  readonly code: KeyringCode;

  constructor(code: KeyringCode, cause?: unknown) {
    super(code, cause === undefined ? undefined : { cause });
    this.name = "KeyringError";
    this.code = code;
  }
}

/** Por qué no se pudo preparar una foto. Que lleve metadatos nunca es un motivo. */
export type ImageCode =
  /** El navegador no sabe abrirla. */
  | "E_IMAGE_UNREADABLE"
  /** El navegador altera los dibujos, y a esta foto hay que girarla, reducirla o convertirla. */
  | "E_IMAGE_CANVAS_BLOCKED";

export class ImageError extends Error {
  readonly code: ImageCode;

  constructor(code: ImageCode, cause?: unknown) {
    super(code, cause === undefined ? undefined : { cause });
    this.name = "ImageError";
    this.code = code;
  }
}
