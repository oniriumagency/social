import type { SignedEvent } from "./events.ts";

/** Un navegador o equipo que hoy puede firmar por la cuenta. */
export interface Device {
  /** Su llave pública. */
  id: string;
  /** El nombre que se le puso. Es público. */
  label: string;
  /** Desde cuándo tiene permiso y hasta cuándo, en segundos. */
  since: number;
  until: number;
  /** Hora de su último permiso: quitarlo tiene que ser posterior o a la vez. */
  grantedAt: number;
}

/**
 * Quién puede firmar, según los `device.grant` y `device.revoke` de la cuenta. Quitar el permiso
 * anula todos los de ese dispositivo hasta ese momento (ADR-052).
 */
export function readDevices(events: readonly SignedEvent[], now: number): Device[] {
  const revoked = new Map<string, number>();
  for (const { kind, content, created_at: at } of events) {
    const { device } = content;
    if (kind !== "device.revoke" || typeof device !== "string") continue;
    revoked.set(device, Math.max(at, revoked.get(device) ?? 0));
  }
  const devices = new Map<string, Device>();
  for (const { kind, content, created_at: at } of events) {
    const { device: id, label, expires_at: until } = content;
    if (kind !== "device.grant" || typeof id !== "string" || typeof until !== "number") continue;
    if (at <= (revoked.get(id) ?? -1) || until <= now) continue;
    const old = devices.get(id);
    const newest = old === undefined || at > old.grantedAt;
    devices.set(id, {
      id,
      label: newest ? (typeof label === "string" ? label : "") : old.label,
      since: Math.min(at, old?.since ?? at),
      until: Math.max(until, old?.until ?? until),
      grantedAt: Math.max(at, old?.grantedAt ?? at),
    });
  }
  return [...devices.values()].sort((a, b) => b.since - a.since || (a.id < b.id ? -1 : 1));
}
