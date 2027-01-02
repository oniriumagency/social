// Vectores dorados en WASM sobre Node (docs/14 §3): mismos archivos que el núcleo nativo.
import { beforeAll, describe, expect, it } from "vitest";

import { runVectorSuite } from "../src/index.ts";
import { loadCoreInNode, loadMembershipInNode, readVectors } from "./load.ts";

beforeAll(loadCoreInNode);

describe("vectores dorados en WASM (Node)", () => {
  for (const [file, expected] of [
    ["envelope.json", 33],
    ["validation.json", 77],
    ["ids.json", 128],
    ["list.json", 123],
    ["account.json", 8],
    ["invite.json", 12],
  ] as const) {
    it(file, () => {
      const report = runVectorSuite(readVectors(file));
      expect(report.failures).toEqual([]);
      expect(report.passed).toBe(expected);
    });
  }

  // Crea y comprueba pruebas de verdad: tarda segundos, más en un equipo cargado.
  it("membership.json, en el módulo de alta", { timeout: 60_000 }, async () => {
    const membership = await loadMembershipInNode();
    const report = membership.runVectorSuite(readVectors("membership.json"));
    expect(report.failures).toEqual([]);
    expect(report.passed).toBe(25);
  });
});
