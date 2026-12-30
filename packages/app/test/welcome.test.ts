import type { Zone, ZoneLevel } from "@social/core/zones";
import { describe, expect, it } from "vitest";

import { browserHomeZone } from "../src/home-zone.ts";
import { codeOf, messageFor } from "../src/welcome/errors.ts";
import { searchZones, zoneName } from "../src/zone-search.ts";

const zone = (id: string, level: ZoneLevel, es: string, parent?: string, en = es): Zone => ({
  id: `z_${id.padEnd(12, "0")}`,
  level,
  names: { es, en },
  source: "admin",
  ...(parent === undefined ? {} : { parent: `z_${parent.padEnd(12, "0")}` }),
});

describe("buscar una zona por su nombre", () => {
  const zones = [
    zone("co", 2, "Colombia"),
    zone("de", 2, "Alemania", undefined, "Germany"),
    zone("a", 3, "Ciudad A", "co"),
    zone("b", 3, "Ciudad B", "co"),
    zone("a1", 5, "San José", "a"),
    zone("b1", 5, "San José", "b"),
    zone("a2", 5, "San José Norte", "a"),
    zone("a3", 5, "Alto San José", "a"),
    zone("a4", 5, "Brisan Josefina", "a"),
    { ...zone("x", 4, ""), names: {} },
  ];
  const names = (query: string, limit?: number) =>
    searchZones(zones, query, "es", limit).map(({ name, within }) => [name, within]);

  it("no cuenta tildes ni mayúsculas, y pone primero las que mejor coinciden", () => {
    expect(names("SAN JOSE")).toEqual([
      ["San José", "Ciudad A"],
      ["San José", "Ciudad B"],
      ["San José Norte", "Ciudad A"],
      ["Alto San José", "Ciudad A"],
      ["Brisan Josefina", "Ciudad A"],
    ]);
  });

  it("encuentra el nombre en otro idioma y enseña el propio", () => {
    expect(names("germany")).toEqual([["Alemania", undefined]]);
  });

  it("no enseña nada sin texto, y nunca más del límite", () => {
    expect(names("  ")).toEqual([]);
    expect(names("no existe")).toEqual([]);
    expect(names("san", 2)).toHaveLength(2);
  });

  it("usa el nombre que haya", () => {
    expect(zoneName({ names: { es: "Bogotá" } }, "en")).toBe("Bogotá");
    expect(zoneName({ names: {} }, "es")).toBeUndefined();
  });
});

describe("la zona guardada", () => {
  const storage = (saved?: string) => {
    const kept = new Map(saved === undefined ? [] : [["social.home-zone", saved]]);
    const fake = {
      getItem: (key: string) => kept.get(key) ?? null,
      setItem: (key: string, value: string) => void kept.set(key, value),
    };
    return () => fake as unknown as Storage;
  };

  it("se guarda sin nada más que lo que se publica y su nombre", () => {
    const open = storage();
    const chosen = zone("a", 3, "Ciudad A", "co");
    browserHomeZone(open).save(chosen);
    expect(browserHomeZone(open).load()).toEqual({ id: chosen.id, level: 3, names: chosen.names });
    expect(open().getItem("social.home-zone")).not.toContain("parent");
  });

  it("si está dañada o no se deja leer, no hay zona", () => {
    const id = "z_a00000000000";
    const damaged = [
      "{",
      "null",
      "[]",
      JSON.stringify({ id: "z_1", level: 3, names: {} }),
      JSON.stringify({ id, level: 6, names: {} }),
      JSON.stringify({ id, level: 3, names: { es: 1 } }),
    ];
    for (const saved of damaged) expect(browserHomeZone(storage(saved)).load()).toBeUndefined();
    const denied = () => {
      throw new Error("sin permiso");
    };
    expect(browserHomeZone(denied).load()).toBeUndefined();
  });
});

describe("los avisos de fallo", () => {
  it("enseñan el código y nunca el mensaje interno", () => {
    expect(codeOf({ code: "E_NETWORK", message: "secreto" })).toBe("E_NETWORK");
    for (const err of [new Error("secreto"), { code: "secreto" }, { code: 7 }, null, "E_X"]) {
      expect(codeOf(err)).toBe("E_UNEXPECTED");
    }
  });

  it("un corte viejo avisa del reloj, y lo desconocido no se calla", () => {
    expect(messageFor("E_CUT_STALE")).toBe("error.clock");
    expect(messageFor("E_ALGO_NUEVO")).toBe("error.unknown");
  });
});
