import type { Zone, ZoneLevel } from "@social/core/zones";
import { describe, expect, it } from "vitest";

import type { SignedEvent } from "../src/index.ts";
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
