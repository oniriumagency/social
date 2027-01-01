import type { InviteInfo, MembershipModule } from "@social/core/membership";
import { CoreError } from "@social/core";
import { loadMembership } from "@social/core/membership";

import { KeyringError, invalidResponse } from "./errors.ts";
import type { SentInvite, StoredKeys } from "./keystore.ts";
import { createListNode, isRejection, withSecret } from "./node.ts";
import type { NodeOptions } from "./node.ts";

/** Una invitación hecha desde este navegador. */
export interface Invitation {
  /** Lo que se da al invitado. Quien lo tenga puede usarlo: por un canal de confianza. */
  code: string;
  /** Hasta cuándo se puede usar, en segundos. */
  expiresAt: number;
  /** Ya está en el nodo. Si no, el código todavía no sirve: `retry` lo vuelve a intentar. */
  delivered: boolean;
}

/** Todo listo para invitar. */
export interface InviteDraft {
  /** Invitaciones que quedan en estos 30 días, sin contar las hechas en otro navegador. */
  left: number;
  /**
   * Pide la huella o el PIN: llámalo al pulsar un botón. Con `share`, el invitado ve cuál es
   * la cuenta de quien invita, y nadie más.
   */
  finish(options: { share: boolean; phrase?: string }): Promise<Invitation>;
}

/** Lo que pasa con un código recibido. */
export type OpenedInvite =
  /** Este navegador ya se inscribió. Lo siguiente es el alta, con `createListMembership`. */
  | { state: "enrolled" }
  | {
      state: "ready";
      expiresAt: number;
      /**
       * Cuenta que dice ser la de quien invita. Nadie lo ha comprobado: solo sirve para
       * preguntar si se quiere seguir.
       */
      from: string | undefined;
      /** Inscribe a la persona. Pide la huella o el PIN: llámalo al pulsar un botón. */
      finish(options?: { phrase?: string }): Promise<void>;
    };

export interface Invitations {
  /** Si este navegador ya se inscribió. `sending` es que no se sabe si llegó. */
  enrollment(): Promise<"none" | "sending" | "enrolled">;
  /** Cuenta que dice ser la de quien invitó, hasta que se conteste si se quiere seguir. */
  inviter(): Promise<string | undefined>;
  forgetInviter(): Promise<void>;
  /** Las que todavía se pueden usar. */
  sent(): Promise<Invitation[]>;
  prepare(signal?: AbortSignal): Promise<InviteDraft>;
  /** Vuelve a enviar lo que no llegó: la inscripción de esta persona y sus invitaciones. */
  retry(signal?: AbortSignal): Promise<void>;
  /** Abre un código recibido. Este navegador ya debe tener las llaves de la cuenta. */
  open(code: string, signal?: AbortSignal): Promise<OpenedInvite>;
}

export interface InvitationOptions extends NodeOptions {
  /** Llave pública que firma las primeras invitaciones. Va en la app, como los testigos. */
  inviteRootKey: string;
}

export function createInvitations(options: InvitationOptions): Invitations {
  const { inviteRootKey } = options;
  const node = createListNode(options);
  const { witnesses, now } = node;

  /** Deja el paquete en el nodo. Repetirlo no hace daño. */
  async function leave(invite: SentInvite, signal?: AbortSignal): Promise<void> {
    const { period, slot, pending } = invite;
    if (pending === undefined) return;
    const headers = { "content-type": "application/octet-stream" };
    const init = { method: "PUT", headers, body: new Uint8Array(pending.parcel) };
    const others = (keys: StoredKeys) =>
      (keys.invites ?? []).filter((i) => i.period !== period || i.slot !== slot);
    try {
      await node.http.call(`/v1/invites/${pending.box}`, init, signal);
    } catch (err) {
      // Ese código nunca servirá: se devuelve la casilla.
      if (isRejection(err)) await node.update((keys) => ({ ...keys, invites: others(keys) }));
      throw err;
    }
    const delivered = { ...invite };
    delete delivered.pending;
    await node.update((keys) => ({ ...keys, invites: [...others(keys), delivered] }));
  }

  async function invite(
    module: MembershipModule,
    cut: Uint8Array,
    { share, phrase }: { share: boolean; phrase?: string },
    signal?: AbortSignal,
  ): Promise<Invitation> {
    const keys = await node.loaded();
    const at = now();
    const { period, free } = slots(module, keys, at);
    // Al azar: el número de casilla se publica al usarla, y no debe decir cuántas van. También
    // evita casi siempre repetir una que se gastó en otro navegador.
    const slot = free[Math.floor(Math.random() * free.length)];
    if (slot === undefined) throw new KeyringError("E_INVITE_LIMIT");
    const { code, parcel, expiresAt } = await withSecret(module, keys, phrase, (secret) =>
      secret.offerInvite({ witnesses, cut, now: at, slot, share }),
    );
    const pending = { box: module.inviteBox(code), parcel };
    const made = { period, slot, expiresAt, code, pending };
    // Se guarda antes de enviar: si se corta la conexión, no se pierde la casilla.
    await node.update((keys) => ({ ...keys, invites: [...current(keys, period, at), made] }));
    await leave(made, signal);
    return { code, expiresAt, delivered: true };
  }

  /** Entrega la inscripción guardada. Repetirla no inscribe dos veces. */
  async function enroll(
    module: MembershipModule,
    entry: Uint8Array,
    signal?: AbortSignal,
  ): Promise<void> {
    let answer: Uint8Array;
    try {
      answer = await node.send(entry, signal);
    } catch (err) {
      if (isRejection(err)) await node.update(withoutEnrollment);
      throw err;
    }
    try {
      module.checkEnrolled(witnesses, inviteRootKey, entry, answer);
    } catch (err) {
      throw err instanceof CoreError ? invalidResponse(err) : err;
    }
    await node.update((keys) => {
      if (keys.enrolled === undefined) return keys;
      const { at, before } = keys.enrolled;
      return { ...keys, enrolled: { at, before } };
    });
  }

  return {
    async enrollment() {
      const enrolled = (await node.store.load())?.enrolled;
      if (enrolled === undefined) return "none";
      return enrolled.entry === undefined ? "enrolled" : "sending";
    },

    async inviter() {
      return (await node.store.load())?.invitedBy;
    },
    forgetInviter: () => node.update((keys) => withInviter(keys, undefined)),

    async sent() {
      const { invites = [] } = await node.loaded();
      return invites.flatMap(({ code, expiresAt, pending }) =>
        code === undefined || expiresAt <= now()
          ? []
          : [{ code, expiresAt, delivered: pending === undefined }],
      );
    },

    async prepare(signal) {
      const module = await loadMembership();
      const { free } = slots(module, await node.loaded(), now());
      if (free.length === 0) throw new KeyringError("E_INVITE_LIMIT");
      const cut = (await node.cuts(module, ["inviters"], signal)).get("inviters");
      if (cut === undefined) throw new KeyringError("E_LIST_EMPTY");
      return { left: free.length, finish: (how) => invite(module, cut, how, signal) };
    },

    async retry(signal) {
      const { enrolled, invites = [] } = await node.loaded();
      if (enrolled?.entry !== undefined) {
        await enroll(await loadMembership(), enrolled.entry, signal);
      }
      for (const made of invites) {
        if (made.expiresAt > now()) await leave(made, signal);
      }
    },

    async open(code, signal) {
      const { enrolled } = await node.loaded();
      const module = await loadMembership();
      if (enrolled !== undefined) {
        try {
          if (enrolled.entry !== undefined) await enroll(module, enrolled.entry, signal);
          return { state: "enrolled" };
        } catch (err) {
          // Aquella ya no vale, por ejemplo porque pasó su hora: se prueba con este código.
          if (!isRejection(err)) throw err;
        }
      }
      const box = module.inviteBox(code);
      const parcel = (await node.http.call(`/v1/invites/${box}`, {}, signal)).bytes;
      const info: InviteInfo = module.openInvite(code, parcel);
      const before = (await node.cuts(module, ["level2"], signal)).get("level2");
      return {
        state: "ready",
        expiresAt: info.expires_at,
        from: info.from,
        async finish({ phrase } = {}) {
          const at = now();
          const entry = await withSecret(module, await node.loaded(), phrase, (secret) =>
            secret.enrollEntry(inviteRootKey, code, parcel, at),
          );
          await node.update((keys) => ({
            ...withInviter(keys, info.from),
            enrolled: { at, before, entry },
          }));
          await enroll(module, entry, signal);
        },
      };
    },
  };
}

function slots(module: MembershipModule, { invites = [] }: StoredKeys, at: number) {
  const { period, count } = module.inviteSlots(at);
  const used = new Set(invites.filter((i) => i.period === period).map((i) => i.slot));
  const free = Array.from({ length: count }, (_, slot) => slot).filter((slot) => !used.has(slot));
  return { period, free };
}

/** Quita lo que ya no hace falta: las de otros periodos y los códigos vencidos. */
function current({ invites = [] }: StoredKeys, period: number, at: number): SentInvite[] {
  return invites
    .filter((i) => i.period === period || i.expiresAt > at)
    .map((i) =>
      i.expiresAt > at ? i : { period: i.period, slot: i.slot, expiresAt: i.expiresAt },
    );
}

function withInviter(keys: StoredKeys, from: string | undefined): StoredKeys {
  const rest = { ...keys };
  delete rest.invitedBy;
  return from === undefined || from === keys.account ? rest : { ...rest, invitedBy: from };
}

function withoutEnrollment(keys: StoredKeys): StoredKeys {
  const rest = withInviter(keys, undefined);
  delete rest.enrolled;
  return rest;
}
