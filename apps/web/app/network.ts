/** Las llaves públicas de la red con la que habla esta versión. */
export interface Network {
  witnesses: readonly string[];
  inviteRootKey: string;
}

const KEY = /^[0-9a-f]{64}$/;

/**
 * Se fijan al compilar: preguntárselas a un servidor no protegería de él (ADR-043). Hasta que
 * la app pueda hablar por Tor (F1-T34) solo se usan en este mismo equipo, porque inscribirse
 * por otra vía diría desde dónde (ADR-032).
 */
export function network(hostname: string): Network | undefined {
  // Next sustituye estos nombres al compilar: hay que escribirlos enteros.
  const witnesses = (process.env.NEXT_PUBLIC_SOCIAL_WITNESSES ?? "").split(",").filter(Boolean);
  const inviteRootKey = process.env.NEXT_PUBLIC_SOCIAL_INVITE_ROOT_KEY ?? "";
  const local = hostname === "localhost";
  const valid = witnesses.length > 0 && [...witnesses, inviteRootKey].every((k) => KEY.test(k));
  return local && valid ? { witnesses, inviteRootKey } : undefined;
}
