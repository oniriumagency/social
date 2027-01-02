#!/usr/bin/env node
// La web ya compilada, en Chromium: el color está puesto antes de pintar, la bienvenida abre con
// su núcleo y su mapa, nada viene de terceros y, fuera de este equipo, está cerrada. El
// recorrido entero lo prueba `packages/app/test/browser-welcome.mjs`.

import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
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
    // `blob:` es la memoria de la propia página.
    if (
      !request
        .url()
        .replace(/^blob:/, "")
        .startsWith(origin)
    )
      foreign.push(request.url());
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

  // Cabeceras (`docs/10` §2): en las páginas, en los archivos y donde no hay nada.
  const nonces = new Set();
  for (const path of ["/", "/", "/moderar", "/nada", "/theme.js", "/v1/list/cut"]) {
    const headers = (await page.request.get(origin + path)).headers();
    assert.match(headers["strict-transport-security"], /max-age=\d{8}/, path);
    assert.equal(headers["x-content-type-options"], "nosniff", path);
    assert.equal(headers["referrer-policy"], "no-referrer", path);
    assert.equal(headers["cross-origin-opener-policy"], "same-origin", path);
    assert.equal(headers["cross-origin-embedder-policy"], "require-corp", path);
    assert.equal(headers["x-powered-by"], undefined, path);
    if (path.startsWith("/v1/")) continue;
    const policy = headers["content-security-policy"];
    assert.doesNotMatch(policy, /unsafe-inline|'unsafe-eval'|https?:|\*/, path);
    nonces.add(policy.match(/'nonce-([0-9a-f]{64})'/)[1]);
  }
  assert.equal(nonces.size, 5, "cada respuesta lleva su propio valor");
  assert.equal(await page.evaluate(() => crossOriginIsolated), true);
  // Las fotos se enseñan desde la memoria del navegador (ADR-053).
  const photo = await page.evaluate(async () => {
    const canvas = Object.assign(document.createElement("canvas"), { width: 9, height: 9 });
    canvas.getContext("2d");
    const blob = await new Promise((resolve) => canvas.toBlob(resolve));
    const image = Object.assign(new Image(), { src: URL.createObjectURL(blob) });
    await image.decode();
    return image.naturalWidth;
  });
  assert.equal(photo, 9);
  console.log("✔ cabeceras de seguridad en todo lo que se sirve");

  // Lo que conseguiría quien colara algo en la página.
  const attacked = await context.newPage();
  await attacked.goto(origin);
  await attacked.getByRole("heading", { level: 1 }).waitFor();
  // Otro servidor de verdad, que lo dejaría pasar todo y apunta lo que le llega.
  const outside = [];
  const stranger = createServer((request, response) => {
    outside.push(request.url);
    response.setHeader("Access-Control-Allow-Origin", "*");
    response.setHeader("Cross-Origin-Resource-Policy", "cross-origin");
    response.end();
  });
  await new Promise((resolve) => stranger.listen(0, "127.0.0.1", resolve));
  const other = `http://127.0.0.1:${stranger.address().port}`;
  assert.equal((await fetch(`${other}/prueba`)).status, 200);
  const escaped = await attacked.evaluate(async (other) => {
    const worked = [];
    const attempt = async (name, run) => {
      try {
        if ((await run()) !== false) worked.push(name);
      } catch {
        // Es lo que se espera.
      }
    };
    const loads = (tag, url) =>
      new Promise((resolve) => {
        const element = Object.assign(document.createElement(tag), {
          onload: () => resolve(true),
          onerror: () => resolve(false),
        });
        if (tag === "link") Object.assign(element, { rel: "stylesheet", href: url });
        else element.src = url;
        document.body.append(element);
      });
    // Lo que se ejecuta desde las herramientas del navegador sí puede usar `eval`: hay que salir.
    await new Promise((resolve) => setTimeout(resolve, 0));
    await attempt("html", () => (document.body.innerHTML += "<img src=x onerror=hacked=1>"));
    await attempt("eval", () => (0, eval)("1"));
    await attempt("función", () => new Function("return 1")());
    await attempt("petición", () => fetch(other));
    await attempt("imagen", () => loads("img", `${other}/pixel.png`));
    await attempt("script", () => loads("script", `${other}/a.js`));
    await attempt("estilos", () => loads("link", `${other}/a.css`));
    await attempt("script en línea", () => {
      const script = document.createElement("script");
      script.append("globalThis.hacked = 1");
      document.body.append(script);
      return "hacked" in globalThis;
    });
    await attempt("estilo en línea", () => {
      const style = document.createElement("style");
      style.append("body { outline: 7px solid }");
      document.body.append(style);
      return getComputedStyle(document.body).outlineWidth === "7px";
    });
    return worked;
  }, other);
  stranger.close();
  assert.deepEqual(escaped, []);
  assert.deepEqual(outside, ["/prueba"], "algo salió hacia otro servidor");
  const framed = await context.newPage();
  await framed.route("http://marco.localhost/", (route) =>
    route.fulfill({ contentType: "text/html", body: `<iframe src="${origin}"></iframe>` }),
  );
  await framed.goto("http://marco.localhost/");
  await framed.waitForTimeout(500);
  assert.equal(await framed.frames()[1].locator("h1").count(), 0, "otra web la metió en un marco");
  console.log("✔ nada colado se ejecuta, ni carga, ni sale");

  // La moderación es otra cuenta, en otra dirección, y no sale en buscadores.
  await page.goto(`${origin}/moderar`);
  await heading("Moderar Social");
  await page.getByRole("button", { name: "Crear la cuenta de moderación" }).waitFor();
  assert.equal(await page.locator('meta[name="robots"]').getAttribute("content"), "noindex");
  await page.goto(`${origin}/nada`).catch(() => undefined);
  await heading("Aquí no hay nada");
  // El navegador apunta el 404 de la propia página.
  assert.match(errors.pop() ?? "", /404/);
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
