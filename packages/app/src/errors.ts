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
 * Error al hablar con la pasarela. No lleva el mensaje del servidor: la interfaz pone el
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
