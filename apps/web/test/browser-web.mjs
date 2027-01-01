#!/usr/bin/env node
// La web ya compilada, en Chromium: el color está puesto antes de pintar, la bienvenida abre con
// su núcleo y su mapa, nada viene de terceros y, fuera de este equipo, está cerrada. El
// recorrido entero lo prueba `packages/app/test/browser-welcome.mjs`.

import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

import { chromium } from "playwright";

const script = fileURLToPath(new URL("../scripts/web.mjs", import.meta.url));
// Dos llaves inventadas: aquí no se llega a hablar con ningún nodo.
const env = {
  ...process.env,
  NEXT_PUBLIC_SOCIAL_WITNESSES: "11".repeat(32),
  NEXT_PUBLIC_SOCIAL_INVITE_ROOT_KEY: "22".repeat(32),
};
const built = spawnSync(process.execPath, [script, "build"], { env, encoding: "utf8" });
assert.equal(built.status, 0, built.stdout + built.stderr);

const server = spawn(process.execPath, [script, "start", "-p", "0"], { env });
const stopped = new Promise((resolve) => server.once("exit", resolve));
let browser;
try {
  const port = await new Promise((resolve, reject) => {
    let output = "";
    server.stdout.on("data", (data) => {
      output += data;
      const found = output.match(/localhost:(\d+)/);
      if (found) resolve(found[1]);
    });
    server.once("exit", () => reject(new Error(output)));
  });
  const origin = `http://localhost:${port}`;

  browser = await chromium.launch();
  const context = await browser.newContext({ locale: "es" });
  const page = await context.newPage();
  const errors = [];
  const foreign = [];
  page.on("pageerror", (error) => errors.push(String(error)));
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  page.on("request", (request) => {
    if (!request.url().startsWith(origin)) foreign.push(request.url());
  });
  // Apunta el color que hay cuando aparece `<body>`, antes de que se pueda pintar nada.
  await page.addInitScript(() => {
    new MutationObserver((_, observer) => {
      if (!document.body) return;
      const { palette, mode } = document.documentElement.dataset;
      globalThis.atFirstPaint = { palette: palette ?? null, mode: mode ?? null };
      observer.disconnect();
    }).observe(document, { childList: true, subtree: true });
  });
  const FACTORY = { palette: null, mode: null };
  const color = () => page.evaluate(() => globalThis.atFirstPaint);
  const heading = (name) => page.getByRole("heading", { level: 1, name }).waitFor();

  await page.goto(origin);
  await heading("Habla con la gente de tu zona");
  assert.deepEqual(await color(), FACTORY);
  const save = (saved) =>
    page.evaluate((text) => localStorage.setItem("social.theme", text), saved);
  await save(JSON.stringify({ palette: "cielo", mode: "dark" }));
  await page.reload();
  await heading("Habla con la gente de tu zona");
  assert.deepEqual(await color(), { palette: "cielo", mode: "dark" });
  const background = await page.evaluate(() => getComputedStyle(document.body).backgroundColor);
  assert.notEqual(background, "rgb(255, 255, 255)");
  // Lo guardado puede estar dañado.
  for (const damaged of ["{", "null", JSON.stringify({ palette: "<b>", mode: "x" })]) {
    await save(damaged);
    await page.reload();
    await heading("Habla con la gente de tu zona");
    assert.deepEqual(await color(), FACTORY);
  }
  console.log("✔ el color guardado está puesto antes de pintar");

  // Crear las palabras usa el núcleo WASM que sirve la propia web.
  await page.getByLabel("Código de invitación").fill("0000-0000-0000-0000-0000-0000-0000-0000");
  await page.getByRole("button", { name: "Crear mi cuenta" }).click();
  await heading("Copia tus 24 palabras");
  const { catalog, files } = JSON.parse(
    await readFile(new URL("../../../data/zones/manifest.json", import.meta.url), "utf8"),
  );
  for (const { name } of files) {
    const served = await page.request.get(`${origin}/v1/zones/packs/${catalog}/${name}`);
    const original = await readFile(new URL(`../../../data/zones/${name}`, import.meta.url));
    assert.ok(original.equals(await served.body()), name);
  }
  assert.match(await (await page.request.get(`${origin}/licenses.txt`)).text(), /Familjen/);
  // En producción la web no hace de intermediaria con el nodo: vería quién se inscribe.
  assert.equal((await page.request.get(`${origin}/v1/list/cut`)).status(), 404);
  // La moderación es otra cuenta, en otra dirección, y no sale en buscadores.
  await page.goto(`${origin}/moderar`);
  await heading("Moderar Social");
  await page.getByRole("button", { name: "Crear la cuenta de moderación" }).waitFor();
  assert.equal(await page.locator('meta[name="robots"]').getAttribute("content"), "noindex");
  assert.deepEqual(foreign, [], "la página pide algo a otro servidor (I-6)");
  assert.deepEqual(errors, []);
  console.log("✔ núcleo, mapa y licencias, sin nada de terceros");

  await page.goto(origin.replace("localhost", "127.0.0.1"));
  await heading("Social todavía no está abierta");
  await page.goto(`${origin.replace("localhost", "127.0.0.1")}/moderar`);
  await heading("Social todavía no está abierta");
  console.log("✔ fuera de este equipo está cerrada");
} finally {
  await browser?.close();
  server.kill();
  await stopped;
}
