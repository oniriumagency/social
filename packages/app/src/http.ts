import { GatewayError, invalidResponse } from "./errors.ts";

const LOCAL_HOSTS = ["localhost", "127.0.0.1", "[::1]"];

export interface HttpOptions {
  /** Dirección del servidor. Con `https`, salvo en este mismo equipo. */
  baseUrl: string;
  /** Lo que se espera por una respuesta, en milisegundos. */
  timeoutMs: number;
  /** Evita que un servidor llene la memoria. */
  maxResponseBytes: number;
  /** Solo en el servidor de la web: por cuenta de quién pide, para el límite de frecuencia. */
  forwardedFor?: string | undefined;
}

export interface Answer {
  status: number;
  bytes: Uint8Array;
}

export interface Http {
  readonly baseUrl: string;
  /** Falla con `GatewayError` si no contesta o si la respuesta es un error. */
  call(path: string, init: RequestInit, signal?: AbortSignal): Promise<Answer>;
}

export function createHttp(options: HttpOptions): Http {
  const { baseUrl, timeoutMs, maxResponseBytes, forwardedFor } = options;
  const base = new URL(baseUrl);
  if (
    base.protocol !== "https:" &&
    !(base.protocol === "http:" && LOCAL_HOSTS.includes(base.hostname))
  ) {
    throw new TypeError("el servidor exige https");
  }
  return {
    baseUrl: base.origin,

    async call(path, init, signal) {
      const timeout = AbortSignal.timeout(timeoutMs);
      try {
        const response = await fetch(base.origin + path, {
          ...init,
          ...(forwardedFor === undefined
            ? {}
            : { headers: { ...init.headers, "X-Forwarded-For": forwardedFor } }),
          // Ni cookies ni página de origen: la API no usa sesiones.
          credentials: "omit",
          referrerPolicy: "no-referrer",
          redirect: "error",
          signal: signal === undefined ? timeout : AbortSignal.any([signal, timeout]),
        });
        const bytes = await readLimited(response, maxResponseBytes);
        if (!response.ok) throw serverError(response.status, bytes);
        return { status: response.status, bytes };
      } catch (err) {
        // Si canceló quien llama, no es un fallo del servidor.
        signal?.throwIfAborted();
        if (err instanceof GatewayError) throw err;
        throw new GatewayError(timeout.aborted ? "E_TIMEOUT" : "E_NETWORK", true, err);
      }
    },
  };
}

async function readLimited(response: Response, maxBytes: number): Promise<Uint8Array> {
  const chunks: Uint8Array[] = [];
  let size = 0;
  // Con un lector y no con `for await`, que no está en todos los navegadores.
  const reader = response.body?.getReader();
  for (;;) {
    const part = await reader?.read();
    if (part?.value === undefined) break;
    size += part.value.length;
    if (size > maxBytes) {
      await reader?.cancel();
      throw invalidResponse();
    }
    chunks.push(part.value);
  }
  const bytes = new Uint8Array(size);
  let at = 0;
  for (const chunk of chunks) {
    bytes.set(chunk, at);
    at += chunk.length;
  }
  return bytes;
}

function serverError(status: number, bytes: Uint8Array): GatewayError {
  const retryable = status === 429 || status >= 500;
  let body: unknown;
  try {
    body = parseJson(bytes);
  } catch {
    // Contestó otro, por ejemplo un proxy.
  }
  const error = isRecord(body) ? body["error"] : undefined;
  const code = isRecord(error) ? error["code"] : undefined;
  return typeof code === "string" && /^E_[A-Z0-9_]{1,62}$/.test(code)
    ? new GatewayError(code, retryable)
    : new GatewayError("E_RESPONSE_INVALID", retryable);
}

export function parseJson(bytes: Uint8Array): unknown {
  try {
    return JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(bytes)) as unknown;
  } catch (err) {
    throw invalidResponse(err);
  }
}

export function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
