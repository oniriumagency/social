import type { SignedEvent } from "./events.ts";

/** Lo que una cuenta dice de sí misma. Los nombres se pueden repetir (ADR-056). */
export interface Profile {
  account: string;
  name: string;
  bio: string;
  /** `cid` de su foto. */
  avatar: string | undefined;
  /** Cuándo lo escribió, en segundos. */
  createdAt: number;
}

/** Lee un `account.profile`. Nada si su contenido no tiene la forma del protocolo (I-9). */
export function readProfile({
  kind,
  account,
  created_at,
  content,
}: SignedEvent): Profile | undefined {
  const { name, bio = "", avatar } = content;
  if (kind !== "account.profile") return undefined;
  if (typeof name !== "string" || name.trim() === "" || typeof bio !== "string") return undefined;
  if (avatar !== undefined && typeof avatar !== "string") return undefined;
  return { account, name, bio, avatar, createdAt: created_at };
}
