/** Error del núcleo con su código estable (`E_SIG_INVALID`, `E_SCHEMA`...). */
export class CoreError extends Error {
  readonly code: string;

  constructor(code: string, detail: string) {
    super(detail === "" ? code : `${code}: ${detail}`);
    this.name = "CoreError";
    this.code = code;
  }
}

/** Llama al núcleo y convierte sus errores en `CoreError`. */
export function call<T>(fn: () => T): T {
  try {
    return fn();
  } catch (err) {
    throw toCoreError(err);
  }
}

/** Como `call`, para lo que el núcleo hace con ayuda del navegador. */
export async function callAsync<T>(fn: () => Promise<T>): Promise<T> {
  try {
    return await fn();
  } catch (err) {
    throw toCoreError(err);
  }
}

function toCoreError(err: unknown): unknown {
  const message = err instanceof Error ? err.message : String(err);
  const match = /^(E_[A-Z0-9_]+)(?::\s*(.*))?$/s.exec(message);
  return match?.[1] === undefined ? err : new CoreError(match[1], match[2] ?? "");
}
