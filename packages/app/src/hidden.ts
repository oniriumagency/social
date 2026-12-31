import { KeyringError } from "./errors.ts";

/** Una cuenta que esta persona no quiere ver. */
export interface HiddenAccount {
  account: string;
  /**
   * `muted`: no sale en las listas, pero sí en las conversaciones y en su perfil. `blocked`: no
   * sale en ningún sitio.
   */
  how: "muted" | "blocked";
  /** Cómo se llamaba entonces. Preguntarlo después diría a la pasarela a quién se ocultó. */
  name: string;
}

/** A quién se silencia y se bloquea. Solo lo sabe este navegador (ADR-059). */
export interface HiddenStore {
  load(owner: string): readonly HiddenAccount[];
  /** Oculta una cuenta, o deja de ocultarla. Devuelve cómo queda la lista. */
  set(
    owner: string,
    account: string,
    hidden: Omit<HiddenAccount, "account"> | undefined,
  ): readonly HiddenAccount[];
}

const KEY = "social.hidden";

export function browserHidden(storage: () => Storage = () => localStorage): HiddenStore {
  function load(owner: string): readonly HiddenAccount[] {
    try {
      const saved: unknown = JSON.parse(storage().getItem(`${KEY}.${owner}`) ?? "[]");
      return Array.isArray(saved) ? saved.filter(isHidden) : [];
    } catch {
      return [];
    }
  }
  return {
    load,
    set(owner, account, hidden) {
      // Se lee otra vez: puede haber cambiado en otra pestaña.
      const others = load(owner).filter((entry) => entry.account !== account);
      const next = hidden === undefined ? others : [...others, { account, ...hidden }];
      try {
        storage().setItem(`${KEY}.${owner}`, JSON.stringify(next));
      } catch (err) {
        throw new KeyringError("E_KEYS_STORAGE", err);
      }
      return next;
    },
  };
}

function isHidden(value: unknown): value is HiddenAccount {
  if (typeof value !== "object" || value === null) return false;
  const { account, how, name } = value as Partial<Record<keyof HiddenAccount, unknown>>;
  return (
    typeof account === "string" &&
    /^[0-9a-f]{64}$/.test(account) &&
    (how === "muted" || how === "blocked") &&
    typeof name === "string"
  );
}
