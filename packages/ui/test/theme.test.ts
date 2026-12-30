import { describe, expect, it } from "vitest";

import { DEFAULT_THEME, loadTheme, saveTheme, type Theme } from "../src/theme.ts";

function memory(initial?: string): () => Storage {
  const values = new Map(initial === undefined ? [] : [["social.theme", initial]]);
  const storage = {
    getItem: (key: string) => values.get(key) ?? null,
    setItem: (key: string, value: string) => void values.set(key, value),
  } as Storage;
  return () => storage;
}

const blocked = (): Storage => {
  throw new DOMException("denied", "SecurityError");
};

describe("tema guardado", () => {
  it("vuelve tal como se guardó", () => {
    const theme: Theme = { palette: "grafito", mode: "dark" };
    const storage = memory();
    expect(saveTheme(theme, storage)).toBe(true);
    expect(loadTheme(storage)).toEqual(theme);
  });

  it.each([undefined, "", "{", "null", "3", "[]"])("con %j usa el de fábrica", (saved) => {
    expect(loadTheme(memory(saved))).toEqual(DEFAULT_THEME);
  });

  it("de lo guardado conserva solo lo que conoce", () => {
    const storage = memory('{"palette":"mora","mode":"neon","x":1}');
    expect(loadTheme(storage)).toEqual({ palette: "mora", mode: "system" });
  });

  it("si el navegador no deja guardar, no falla", () => {
    expect(loadTheme(blocked)).toEqual(DEFAULT_THEME);
    expect(saveTheme(DEFAULT_THEME, blocked)).toBe(false);
  });
});
