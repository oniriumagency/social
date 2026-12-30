import { describe, expect, it } from "vitest";

import { en } from "../src/en.ts";
import { es } from "../src/es.ts";
import { createTranslator, pickLocale } from "../src/index.ts";

const holes = (text: string) => (text.match(/\{\w+\}/g) ?? []).sort();

describe("textos", () => {
  it("los dos idiomas tienen las mismas claves, sin vacíos y con los mismos huecos", () => {
    expect(Object.keys(en).sort()).toEqual(Object.keys(es).sort());
    for (const key of Object.keys(es) as (keyof typeof es)[]) {
      expect(es[key].trim(), key).not.toBe("");
      expect(en[key].trim(), key).not.toBe("");
      expect(holes(en[key]), key).toEqual(holes(es[key]));
    }
  });

  it("rellena los huecos y no interpreta lo que se le pasa", () => {
    const t = createTranslator("es");
    expect(t.text("zone.talkingIn", { zone: "Chapinero" })).toBe("Se habla en Chapinero");
    expect(t.text("zone.talkingIn", { zone: "$& {zone}" })).toBe("Se habla en $& {zone}");
    expect(t.text("zone.talkingIn")).toBe("Se habla en {zone}");
  });
});

describe("idioma", () => {
  it("toma el primero que tengamos y cae al español", () => {
    expect(pickLocale(["fr-FR", "en-GB", "es"])).toBe("en");
    expect(pickLocale(["es-CO"])).toBe("es");
    expect(pickLocale(["fr"])).toBe("es");
    expect(pickLocale([])).toBe("es");
  });
});

describe("tiempo y números", () => {
  const now = Date.UTC(2026, 11, 29, 12);
  const t = createTranslator("en");

  // La abreviatura exacta depende de la versión de Unicode del motor.
  it("dice hace cuánto", () => {
    expect(t.ago(now - 4 * 60_000, now)).toMatch(/^4 ?m(in)? ago$/);
    expect(t.ago(now - 3 * 3_600_000, now)).toMatch(/^3 ?h(r)? ago$/);
    expect(t.ago(now - 5_000, now)).toBe("now");
    expect(createTranslator("es").ago(now - 5_000, now)).toBe("ahora");
  });

  it("un reloj adelantado no habla del futuro, y lo viejo lleva fecha", () => {
    expect(t.ago(now + 120_000, now)).toBe("now");
    expect(t.ago(now - 30 * 86_400_000, now)).toBe("Nov 29, 2026");
  });

  it("dice un día y una hora", () => {
    const at = new Date(2026, 8, 22, 5, 50).getTime();
    expect(createTranslator("es").moment(at)).toMatch(/^22 sept?,? 5:50/);
    expect(t.moment(at)).toMatch(/^Sep 22,? 5:50/);
  });

  it("acorta los números", () => {
    expect(t.count(12)).toBe("12");
    expect(t.count(1234)).toBe("1.2K");
  });
});
