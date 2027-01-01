import { initCore } from "@social/core";

import type { FeedOptions, GatewayClient, ModerationPage, ReportQueue } from "./client.ts";
import { GatewayError } from "./errors.ts";
import { createGranter } from "./grant.ts";
import type { Keyring } from "./keyring.ts";
import type { ModActionKind, ReportReason } from "./mod-actions.ts";

export interface ModDraft {
  /** Una publicación, un perfil, una cuenta o la huella de una imagen. */
  target: string;
  action: ModActionKind;
  /** Queda a la vista de todos. */
  reason: ReportReason;
  /** `createdAt` de la acción que se deshace: la nueva tiene que ser posterior. */
  after?: number | undefined;
}

/** Lo que hace quien modera, con una cuenta aparte de la personal (ADR-060). */
export interface Moderator {
  /** Lo que espera una decisión. */
  reports(signal?: AbortSignal): Promise<ReportQueue>;
  /** Lo oculto, suspendido y bloqueado ahora. */
  inForce(options?: FeedOptions, signal?: AbortSignal): Promise<ModerationPage>;
  /** Firma y publica una decisión. Pide huella o PIN, o la frase. */
  act(draft: ModDraft, phrase?: string): Promise<void>;
  /** Borra los reportes sobre algo, sin hacer nada más. Pide lo mismo que `act`. */
  dismiss(target: string, phrase?: string): Promise<void>;
}

export interface ModeratorOptions {
  gateway: GatewayClient;
  keyring: Keyring;
  /** Hora actual, en segundos. */
  now?: () => number;
}

export function createModerator({ gateway, keyring, ...options }: ModeratorOptions): Moderator {
  const now = options.now ?? (() => Math.floor(Date.now() / 1000));
  const granter = createGranter(gateway, keyring);
  /** Hora de la última acción sobre cada cosa: dos del mismo segundo no tendrían orden. */
  const actedAt = new Map<string, number>();

  async function read<T>(ask: () => Promise<T>): Promise<T> {
    await initCore();
    await granter.grant();
    try {
      return await ask();
    } catch (err) {
      if (err instanceof GatewayError && !err.retryable) granter.forget();
      throw err;
    }
  }

  return {
    reports: (signal) => read(() => gateway.reports(keyring.sign, now(), signal)),
    inForce: (options, signal) =>
      read(() => gateway.moderation(keyring.sign, now(), options, signal)),

    async dismiss(target, phrase) {
      await gateway.dismissReports(target, await keyring.dismissReports(target, now(), phrase));
    },

    async act({ target, action, reason, after = 0 }, phrase) {
      const at = Math.max(now(), Math.max(after, actedAt.get(target) ?? 0) + 1);
      const event = await keyring.moderate({ target, action, reason, at }, phrase);
      await gateway.publish(event);
      actedAt.set(target, at);
    },
  };
}
