import { readFileSync } from "node:fs";

import { describe, expect, it } from "vitest";

import { DEFAULT_THEME, PALETTES } from "../src/theme.ts";

const css = readFileSync(new URL("../src/palettes.css", import.meta.url), "utf8");

type Colors = Record<string, string>;

/** Lee los colores de un bloque: los de día y los de noche. */
function read(palette: string): { light: Colors; dark: Colors } {
  const block = css.split(`[data-palette="${palette}"] {`)[1]?.split("}")[0] ?? "";
  const light: Colors = {};
  const dark: Colors = {};
  const line = /--([\w-]+): light-dark\((#[0-9a-f]{6}), (#[0-9a-f]{6})\);/g;
  for (const [, name = "", day = "", night = ""] of block.matchAll(line)) {
    light[name] = day;
    dark[name] = night;
  }
  return { light, dark };
}

function luminance(color: string): number {
  const [r = 0, g = 0, b = 0] = [1, 3, 5].map((at) => {
    const value = parseInt(color.slice(at, at + 2), 16) / 255;
    return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a: string, b: string): number {
  const [light = 0, dark = 0] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (light + 0.05) / (dark + 0.05);
}

const NAMES = Object.keys(read(DEFAULT_THEME.palette).light);
/** Qué se escribe sobre qué. */
const TEXT_ON = [
  ["ink", "ground"],
  ["ink", "here"],
  ["ink", "far"],
  ["muted", "ground"],
  ["muted", "here"],
  ["muted", "far"],
  ["on-action", "action"],
] as const;

describe("colores", () => {
  it("el archivo tiene justo los colores que se pueden escoger", () => {
    const found = [...css.matchAll(/\[data-palette="(\w+)"\]/g)].map(([, name]) => name);
    expect(found).toEqual([...PALETTES]);
    expect(NAMES).toHaveLength(12);
  });

  it.each(PALETTES)("%s tiene todos los tonos y el texto se lee (AA)", (palette) => {
    const { light, dark } = read(palette);
    for (const [mode, colors] of Object.entries({ light, dark })) {
      expect(Object.keys(colors)).toEqual(NAMES);
      for (const [text, back] of TEXT_ON) {
        const ratio = contrast(colors[text] ?? "", colors[back] ?? "");
        expect(ratio, `${palette} ${mode}: ${text} sobre ${back}`).toBeGreaterThanOrEqual(4.5);
      }
    }
  });
});
