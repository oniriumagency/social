import type { SignedEvent } from "./events.ts";

/** Por qué se reporta, y por qué se modera. Son los códigos del protocolo (ADR-059). */
export const REPORT_REASONS = [
  "spam",
  "scam",
  "impersonation",
  "harassment",
  "violence",
  "private_info",
  "sexual",
  "minors",
  "other",
] as const;
export type ReportReason = (typeof REPORT_REASONS)[number];

/** Lo que puede hacer quien modera (ADR-060). */
export const MOD_ACTIONS = ["hide", "remove", "suspend", "block_media", "restore"] as const;
export type ModActionKind = (typeof MOD_ACTIONS)[number];

/** Una decisión de moderación, firmada por quien modera. */
export interface ModAction {
  id: string;
  /** Una publicación, un perfil, una cuenta o la huella de una imagen, según `action`. */
  target: string;
  action: ModActionKind;
  reason: ReportReason;
  /** En segundos. */
  createdAt: number;
}

/** Lo que dura una suspensión (`docs/05` §12). */
const SUSPENSION_SECONDS = 180 * 24 * 60 * 60;
export const suspendedUntil = ({ createdAt }: ModAction): number => createdAt + SUSPENSION_SECONDS;

/**
 * Lee un `mod.action`. Nada si su contenido no tiene la forma del protocolo (I-9). La firma dice
 * quién lo decidió, no que esta pasarela lo reconozca: eso solo lo sabe ella.
 */
export function readModAction(event: SignedEvent): ModAction | undefined {
  const { id, kind, account, signer, created_at: createdAt, content } = event;
  const { target, action: what, reason_code: why } = content;
  // Una acción la firma la llave principal, nunca un dispositivo.
  if (kind !== "mod.action" || signer !== account) return undefined;
  const action = MOD_ACTIONS.find((known) => known === what);
  if (action === undefined || typeof target !== "string") return undefined;
  const reason = REPORT_REASONS.find((known) => known === why) ?? "other";
  return { id, target, action, reason, createdAt };
}
