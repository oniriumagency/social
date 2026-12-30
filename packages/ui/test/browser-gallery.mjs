// Los componentes en Chromium: accesibilidad (axe, WCAG AA) en cada color, de día y de noche;
// teclado; ancho de teléfono pequeño; y nada que venga de terceros (I-6).
// Con SOCIAL_UI_SHOTS=<carpeta> guarda además una captura de cada color.

import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import tailwindcss from "@tailwindcss/vite";
import { chromium } from "playwright";
import { createServer } from "vite";

const PALETTES = ["maiz", "cerros", "cielo", "mora", "grafito"];
const AXE = createRequire(import.meta.url).resolve("axe-core/axe.min.js");
const shots = process.env["SOCIAL_UI_SHOTS"];

const server = await createServer({
  root: fileURLToPath(new URL("./gallery", import.meta.url)),
  configFile: false,
  logLevel: "error",
  plugins: [tailwindcss()],
  server: {
    host: "127.0.0.1",
    port: 0,
    fs: { allow: [fileURLToPath(new URL("../../..", import.meta.url))] },
  },
});
await server.listen();
const origin = `http://127.0.0.1:${server.httpServer.address().port}`;
const browser = await chromium.launch();

try {
  const context = await browser.newContext({ viewport: { width: 320, height: 700 }, locale: "es" });
  const page = await context.newPage();
  const errors = [];
  const foreign = [];
  page.on("pageerror", (error) => errors.push(String(error)));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
  page.on("request", (request) => {
    const url = request.url();
    if (!url.startsWith(origin) && !url.startsWith("data:")) foreign.push(url);
  });

  await page.goto(origin);
  await page.getByRole("heading", { name: "Se habla en Chapinero" }).waitFor();
  assert.ok(
    await page.evaluate(async () => {
      await document.fonts.ready;
      return [...document.fonts].some(({ status }) => status === "loaded");
    }),
    "la letra propia no cargó",
  );

  const width = await page.evaluate(() => document.documentElement.scrollWidth);
  assert.equal(width, 320, "la página se sale del ancho de un teléfono pequeño");

  // Teclado: las flechas cambian la escala y el color, y el foco se ve.
  await page.getByRole("radio", { name: "Localidad" }).focus();
  await page.keyboard.press("ArrowRight");
  assert.ok(await page.getByRole("radio", { name: "Ciudad" }).isChecked());
  const outline = await page
    .locator("label", { has: page.getByRole("radio", { name: "Ciudad" }) })
    .evaluate((label) => getComputedStyle(label).outlineStyle);
  assert.equal(outline, "solid", "el foco no se ve en el selector de escala");
  await page.getByRole("radio", { name: "Maíz" }).focus();
  await page.keyboard.press("ArrowRight");
  assert.equal(await page.locator("html").getAttribute("data-palette"), "cerros");

  // El color escogido sigue ahí al volver a abrir.
  await page.reload();
  await page.getByRole("radio", { name: "Cerros" }).waitFor();
  assert.ok(await page.getByRole("radio", { name: "Cerros" }).isChecked());

  await page.addScriptTag({ path: AXE });
  const grounds = new Set();
  for (const palette of PALETTES) {
    for (const mode of ["light", "dark"]) {
      await page.locator(`input:has(+ svg[data-palette="${palette}"])`).check();
      await page.getByRole("radio", { name: mode === "light" ? "Claro" : "Oscuro" }).check();
      const { ground, violations } = await page.evaluate(async () => {
        const result = await globalThis.axe.run(document, {
          runOnly: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"],
        });
        return {
          ground: getComputedStyle(document.body).backgroundColor,
          violations: result.violations.map(
            ({ id, nodes }) => `${id}: ${nodes.map((node) => node.html).join(" | ")}`,
          ),
        };
      });
      assert.deepEqual(violations, [], `${palette}, ${mode}`);
      if (mode === "dark") grounds.add(ground);
      if (shots) {
        await page.screenshot({ path: join(shots, `${palette}-${mode}.png`), fullPage: true });
      }
    }
  }
  assert.equal(grounds.size, PALETTES.length, "hay colores que no se aplican");

  // Sin modo escogido, manda el del equipo.
  await page.getByRole("radio", { name: "Como el equipo" }).check();
  const ground = () => page.evaluate(() => getComputedStyle(document.body).backgroundColor);
  await page.emulateMedia({ colorScheme: "light" });
  assert.equal(await ground(), "rgb(255, 255, 255)");
  await page.emulateMedia({ colorScheme: "dark" });
  assert.notEqual(await ground(), "rgb(255, 255, 255)");

  assert.deepEqual(foreign, [], "peticiones a terceros");
  assert.deepEqual(errors, []);
  console.log("ok: 5 colores, claro y oscuro, sin fallos de accesibilidad");
} finally {
  await browser.close();
  await server.close();
}
