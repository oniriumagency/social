import type { Zone, ZoneLevel } from "@social/core/zones";
import { describe, expect, it } from "vitest";

import type { SignedEvent } from "../src/index.ts";
import { readDevices } from "../src/devices.ts";
import { browserHidden } from "../src/hidden.ts";
import { browserHomeZone } from "../src/home-zone.ts";
import { readPlace } from "../src/home/places.ts";
import { toEntries } from "../src/home/timeline.tsx";
import { readPost } from "../src/posts.ts";
import { readProfile } from "../src/profiles.ts";
import { cleanText, countLetters } from "../src/publish.ts";
import { firstOpen, isInside, ladder } from "../src/zone-ladder.ts";

const zone = (id: string, level: ZoneLevel, parent?: string): Zone => ({
  id,
  level,
  names: {},
  source: "admin",
  ...(parent === undefined ? {} : { parent }),
});
const zones = [
  zone("global", 0),
  zone("country", 2, "global"),
  zone("city", 3, "country"),
  zone("locality", 4, "city"),
  zone("barrio", 5, "locality"),
  // Un catálogo dañado no cuelga la app.
  zone("loop", 4, "loop"),
];

describe("escalera de zonas", () => {
  it("sube hasta la global, y nada si la zona no existe", () => {
    const ids = ladder(zones, "locality").map(({ id }) => id);
    expect(ids).toEqual(["locality", "city", "country", "global"]);
    expect(ladder(zones, "otra")).toEqual([]);
    expect(ladder(zones, "loop")).toHaveLength(1);
    expect(isInside(zones, "barrio", "city")).toBe(true);
    expect(isInside(zones, "city", "barrio")).toBe(false);
  });

  it("publica en la primera abierta, sin pasar de la precisión", () => {
    const first = (open: string[], precision?: number) =>
      firstOpen(zones, "barrio", new Set(open), precision)?.id;
    expect(first(["barrio", "locality", "city"])).toBe("barrio");
    expect(first(["barrio", "locality", "city"], 4)).toBe("locality");
    expect(first(["city"])).toBe("city");
    expect(first([])).toBe("global");
  });
});

describe("leer una publicación", () => {
  const good = { text: "Hola", lang: "es", zone: { id: "z_a", mode: "live" }, media: ["b3_a"] };
  const read = (content: Record<string, unknown>) =>
    readPost({
      kind: "post.create",
      id: "1",
      account: "2",
      created_at: 3,
      content,
    } as unknown as SignedEvent);

  it("acepta la forma del protocolo", () => {
    expect(read(good)).toEqual({
      id: "1",
      account: "2",
      text: "Hola",
      lang: "es",
      createdAt: 3000,
      zone: "z_a",
      mode: "live",
      media: ["b3_a"],
      reply: undefined,
    });
    expect(read({ ...good, reply_to: "a", root: "b" })?.reply).toEqual({ to: "a", root: "b" });
  });

  it.each([
    { text: 1 },
    { reply_to: "a" },
    { root: "a" },
    { reply_to: "a", root: 1 },
    { lang: undefined },
    { zone: null },
    { zone: { id: 1, mode: "live" } },
    { zone: { id: "z_a", mode: "otro" } },
    { media: "b3_a" },
    { media: [1] },
    { media: ["a", "b", "c", "d", "e"] },
  ])("descarta %j", (change) => {
    expect(read({ ...good, ...change })).toBeUndefined();
  });
});

describe("leer un perfil", () => {
  const read = (content: Record<string, unknown>, kind = "account.profile") =>
    readProfile({ kind, account: "2", created_at: 3, content } as unknown as SignedEvent);

  it("acepta la forma del protocolo y descarta lo demás", () => {
    const bare = { account: "2", name: "Ana", bio: "", avatar: undefined, createdAt: 3 };
    expect(read({ name: "Ana" })).toEqual(bare);
    expect(read({ name: "Ana", bio: "Hola", avatar: "b3_a" })).toMatchObject({ avatar: "b3_a" });
    for (const bad of [{}, { name: " " }, { name: "Ana", bio: 1 }, { name: "Ana", avatar: 1 }]) {
      expect(read(bad)).toBeUndefined();
    }
    expect(read({ name: "Ana" }, "post.create")).toBeUndefined();
  });
});

describe("lo que publican unas cuentas", () => {
  const event = (id: string, account: string, kind: string, content: object) =>
    ({ id, account, kind, created_at: 1, content }) as unknown as SignedEvent;
  const words = { text: "Hola", lang: "es", zone: { id: "z_a", mode: "home" } };

  it("junta cada republicación con lo que cita, y no deja pasar lo de otros", () => {
    const page = {
      events: [
        event("1", "ana", "post.create", words),
        event("2", "ana", "post.repost", { target: "9" }),
        event("3", "ana", "post.repost", { target: "no llegó" }),
        event("4", "eva", "post.create", words),
        event("5", "ana", "post.create", { ...words, reply_to: "1", root: "1" }),
      ],
      reposted: [event("9", "leo", "post.create", words)],
      info: new Map(),
      authors: new Map(),
    };
    const entries = toEntries(page, (account) => account === "ana");
    expect(entries.map(({ post, by }) => [post.id, by])).toEqual([
      ["1", undefined],
      ["9", "ana"],
    ]);
  });
});

describe("direcciones", () => {
  it("lo que no se entiende es el inicio", () => {
    const id = "a".repeat(64);
    expect(readPlace(`#p/${id}`)).toEqual({ screen: "thread", id });
    expect(readPlace(`#c/${id}`)).toEqual({ screen: "account", id });
    expect(readPlace("#cuenta/editar")).toEqual({ screen: "edit" });
    for (const hash of ["", "#", "#c/1", `#x/${id}`, `#c/${id}0`]) {
      expect(readPlace(hash)).toEqual({ screen: "home" });
    }
  });
});

describe("texto", () => {
  it("se cuenta como lo ve una persona y se publica en NFC", () => {
    expect(countLetters(" 👨‍👩‍👧 e\u0301 ")).toBe(3);
    expect(cleanText(" e\u0301 ")).toBe("é");
  });
});

/** Lo que se usa de `localStorage`. */
function storage(broken = false): () => Storage {
  const saved = new Map<string, string>();
  const fake = {
    getItem: (key: string) => saved.get(key) ?? null,
    setItem: (key: string, value: string) => {
      if (broken) throw new Error("lleno");
      saved.set(key, value);
    },
  };
  return () => fake as unknown as Storage;
}

describe("a quién no se quiere ver", () => {
  const [ana, eva] = ["a".repeat(64), "e".repeat(64)];

  it("se guarda por cuenta, y silenciar se puede cambiar por bloquear", () => {
    const store = browserHidden(storage());
    store.set("yo", ana, { how: "muted", name: "Ana" });
    store.set("yo", eva, { how: "muted", name: "Eva" });
    const list = store.set("yo", ana, { how: "blocked", name: "Ana" });
    expect(list.map(({ account, how }) => [account, how])).toEqual([
      [eva, "muted"],
      [ana, "blocked"],
    ]);
    expect(store.load("yo")).toEqual(list);
    expect(store.load("otra")).toEqual([]);
    expect(store.set("yo", eva, undefined)).toHaveLength(1);
  });

  it("descarta lo que no se entiende y avisa si no se puede guardar", () => {
    const place = storage();
    place().setItem("social.hidden.yo", JSON.stringify([{ account: "1", how: "muted" }, null]));
    expect(browserHidden(place).load("yo")).toEqual([]);
    place().setItem("social.hidden.yo", "{");
    expect(browserHidden(place).load("yo")).toEqual([]);
    expect(() => browserHidden(storage(true)).set("yo", ana, { how: "muted", name: "" })).toThrow(
      expect.objectContaining({ code: "E_KEYS_STORAGE" }) as Error,
    );
  });
});

describe("la zona fija", () => {
  const home = (id: string) => ({ id: `z_${id.repeat(12)}`, level: 4 as const, names: { es: id } });
  const week = 7 * 24 * 60 * 60;

  it("se cambia una vez cada 7 días, sin contar la primera elección", () => {
    const store = browserHomeZone(storage());
    store.save(home("a"));
    expect(store.nextChange(1000)).toBeUndefined();
    // Elegir la misma no gasta el cambio.
    store.change(home("a"), 1000);
    store.change(home("b"), 1000);
    expect(store.load()).toEqual(home("b"));
    expect(store.nextChange(1000 + week - 1)).toBe(1000 + week);
    expect(() => {
      store.change(home("c"), 1000 + week - 1);
    }).toThrow(expect.objectContaining({ code: "E_ZONE_CHANGE_LIMIT" }) as Error);
    expect(store.load()).toEqual(home("b"));
    store.change(home("c"), 1000 + week);
    expect(store.load()).toEqual(home("c"));
  });

  it("un reloj que estaba adelantado no la deja fija para siempre", () => {
    const store = browserHomeZone(storage());
    store.save(home("a"));
    store.change(home("b"), 9_000_000);
    expect(store.nextChange(1000)).toBeUndefined();
  });
});

describe("los navegadores con permiso", () => {
  const grant = (device: string, created_at: number, expires_at: number, label = "Web") =>
    ({
      kind: "device.grant",
      created_at,
      content: { device, expires_at, label },
    }) as unknown as SignedEvent;
  const revoke = (device: string, created_at: number) =>
    ({ kind: "device.revoke", created_at, content: { device } }) as unknown as SignedEvent;

  it("junta las renovaciones y quita los vencidos y los retirados", () => {
    const events = [
      grant("a", 10, 100),
      grant("a", 50, 150, "Portátil"),
      grant("b", 20, 40),
      grant("c", 30, 200),
      revoke("c", 30),
      grant("d", 10, 200),
      revoke("d", 20),
      grant("d", 25, 200),
    ];
    const expected = [
      { id: "d", label: "Web", since: 25, until: 200, grantedAt: 25 },
      { id: "a", label: "Portátil", since: 10, until: 150, grantedAt: 50 },
    ];
    expect(readDevices(events, 60)).toEqual(expected);
    expect(readDevices(events.reverse(), 60)).toEqual(expected);
  });
});
