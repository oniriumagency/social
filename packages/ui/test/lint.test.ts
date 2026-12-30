import { Linter } from "eslint";
import { describe, expect, it } from "vitest";

import base from "@social/config/eslint";

const linter = new Linter();
const problems = (jsx: string, filename = "src/x.tsx") =>
  linter
    .verify(`export const X = (p) => ${jsx};`, base as Linter.Config[], { filename })
    .filter(({ ruleId }) => ruleId === "no-restricted-syntax" || ruleId === null).length;

describe("regla de lint: ningún texto fijo en componentes", () => {
  it.each([
    "<p>Hola</p>",
    "<p>{'Hola'}</p>",
    "<p>{`Hola ${p.name}`}</p>",
    "<p>{p.a ? 'Sí' : p.b}</p>",
    "<p>{p.a && 'Sí'}</p>",
    "<>Hola</>",
    '<button aria-label="Cerrar" />',
    "<img alt={'Un perro'} />",
    "<input placeholder={p.a ? 'Busca' : p.b} />",
    '<TextField label="Nombre" />',
  ])("rechaza %s", (jsx) => {
    expect(problems(jsx)).toBeGreaterThan(0);
  });

  it.each([
    "<p>{p.t.text('nav.home')}</p>",
    '<p className="font-bold" lang="es">{p.text}</p>',
    '<p>{p.a ? <Icon name="far" /> : null} · 3</p>',
    "<img alt={p.alt} />",
  ])("acepta %s", (jsx) => {
    expect(problems(jsx)).toBe(0);
  });
});
