#!/usr/bin/env node
// Leer y publicar en un navegador de verdad (Chromium), con firmas, fotos y mapa de verdad y una
// pasarela de mentira. En cada pantalla: accesibilidad (axe, WCAG AA) y ancho de teléfono
// pequeño. Con SOCIAL_APP_SHOTS=<carpeta> guarda una captura de cada una.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import tailwindcss from "@tailwindcss/vite";
import { chromium } from "playwright";
import { createServer } from "vite";

import { initCore, verifyEnvelope } from "../../core/src/index.ts";
import { createKeyring } from "../src/keyring.ts";
import { fakeNode } from "./list-app.mjs";

const root = fileURLToPath(new URL("../../../", import.meta.url));
const zonesUrl = new URL("../../../data/zones/", import.meta.url);
const wasm = new URL("../../core/src/generated/social_core_bg.wasm", import.meta.url);
await initCore(await readFile(wasm));
const AXE = createRequire(import.meta.url).resolve("axe-core/axe.min.js");
const shots = process.env["SOCIAL_APP_SHOTS"];

const { catalog, files } = JSON.parse(await readFile(new URL("manifest.json", zonesUrl), "utf8"));
const zones = JSON.parse(await readFile(new URL("catalog.json", zonesUrl), "utf8"));
const named = (name, level) => zones.find((z) => z.names.es === name && z.level === level);
const ladder = (id) => {
  const zone = zones.find((z) => z.id === id);
  return zone === undefined ? [] : [id, ...ladder(zone.parent)];
};
const bogota = named("Bogotá", 3);
const suba = named("Suba", 4);
const usaquen = named("Usaquén", 4);
const barrio = zones.find((z) => z.parent === suba.id);
const spain = named("España", 2);
const open = zones.filter((z) => z.level <= 3).map((z) => z.id);

const { node, requests, handle } = fakeNode();
for (const { name } of files) {
  node.packs.set(`/v1/zones/packs/${catalog}/${name}`, await readFile(new URL(name, zonesUrl)));
}

/** Una persona inventada, con sus llaves en la memoria de esta prueba. */
async function person() {
  let keys;
  const store = {
    load: async () => keys,
    add: async (k) => void (keys = k),
    save: async (k) => void (keys = k),
    clear: async () => void (keys = undefined),
  };
  const keyring = createKeyring({ store });
  const pending = await keyring.create();
  pending.confirm(pending.phrase("es"));
  await pending.finish({ label: "prueba", passkey: false });
  return keyring;
}
const start = Math.floor(Date.now() / 1000);
const someone = await person();
const post = (text, zone, mode, ago) =>
  someone.sign({
    kind: "post.create",
    created_at: start - ago,
    tags: [],
    content: { text, lang: "es", zone: { id: zone.id, mode } },
  });

/** Lo que guarda la pasarela. */
const events = [
  await post("Se fue la luz en la loma", bogota, "home", 100),
  await post("Saludos desde lejos", suba, "remote", 200),
];
for (let i = 0; i < 25; i++) events.push(await post(`Mensaje ${i}`, bogota, "live", 300 + i));
const gateway = { trick: [], fail: undefined, received: [] };

const json = (res, status, body) =>
  res.writeHead(status, { "content-type": "application/json" }).end(JSON.stringify(body));

async function serve(req, res) {
  const url = new URL(req.url, "http://x");
  if (url.pathname === "/v1/zones/open") return json(res, 200, { zones: open });
  if (url.pathname === "/v1/feed") {
    const zone = url.searchParams.get("zone");
    const from = Number(url.searchParams.get("cursor") ?? 0);
    const limit = Number(url.searchParams.get("limit"));
    const inside = events
      .filter((e) => ladder(JSON.parse(e).content.zone.id).includes(zone))
      .sort((a, b) => JSON.parse(b).created_at - JSON.parse(a).created_at);
    const page = [...(from === 0 ? gateway.trick : []), ...inside.slice(from, from + limit)];
    const next = from + limit < inside.length ? { next: String(from + limit) } : {};
    return json(res, 200, { events: page, ...next });
  }
  if (url.pathname === "/v1/events") {
    const chunks = [];
    for await (const chunk of req) chunks.push(chunk);
    const text = Buffer.concat(chunks).toString();
    const event = JSON.parse(verifyEnvelope(text));
    gateway.received.push(event);
    const known = events.includes(text);
    if (event.kind === "post.create" && !known) events.push(text);
    if (event.kind === "post.create" && gateway.fail) return gateway.fail(res);
    return json(res, known ? 200 : 201, { id: event.id });
  }
  return handle(req, res);
}

const server = await createServer({
  root: fileURLToPath(new URL("./home", import.meta.url)),
  configFile: false,
  logLevel: "error",
  plugins: [
    tailwindcss(),
    {
      name: "pasarela-de-mentira",
      configureServer: ({ middlewares }) => {
        middlewares.use((req, res, next) => {
          if (req.url?.startsWith("/v1/")) void serve(req, res);
          else next();
        });
      },
    },
  ],
  server: { host: "127.0.0.1", port: 0, fs: { allow: [root] } },
});
await server.listen();
const origin = `http://localhost:${server.httpServer.address().port}`;
const browser = await chromium.launch();
const errors = [];
const foreign = [];
const traffic = [];
let shot = 0;

try {
  const context = await browser.newContext({
    viewport: { width: 320, height: 700 },
    locale: "es",
  });
  const page = await context.newPage();
  page.setDefaultTimeout(10_000);
  page.on("pageerror", (error) => errors.push(String(error)));
  page.on("console", (message) => {
    const expected = message.text().startsWith("Failed to load resource");
    if (message.type() === "error" && !expected) errors.push(message.text());
  });
  page.on("request", (request) => {
    const url = request.url();
    if (!url.startsWith(origin) && !/^(data|blob):/.test(url)) foreign.push(url);
    traffic.push(`${url}\n${request.postDataBuffer()?.toString("latin1") ?? ""}`);
  });
  const at = (params) => page.goto(`${origin}/?${new URLSearchParams(params)}`);
  const press = (name) => page.getByRole("button", { name, exact: true }).click();
  const heading = (name) => page.getByRole("heading", { level: 1, name, exact: true });
  const screen = async (title, { arriving = true } = {}) => {
    await heading(title).waitFor();
    if (arriving) {
      const focused = await heading(title).evaluate((h) => h === document.activeElement);
      assert.ok(focused, `el foco no está en «${title}»`);
    }
    const width = await page.evaluate(() => document.documentElement.scrollWidth);
    assert.equal(width, 320, `«${title}» se sale del ancho de un teléfono pequeño`);
    await page.addScriptTag({ path: AXE });
    const violations = await page.evaluate(async () => {
      const result = await globalThis.axe.run(document, {
        runOnly: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"],
      });
      return result.violations.map(
        ({ id, nodes }) => `${id}: ${nodes.map((n) => n.html).join(" | ")}`,
      );
    });
    assert.deepEqual(violations, [], title);
    if (shots) {
      shot += 1;
      await page.screenshot({ path: join(shots, `home-${String(shot).padStart(2, "0")}.png`) });
    }
  };
  const list = page.getByRole("list", { name: "Publicaciones" });
  const count = async (n) => {
    await page.waitForFunction((n) => document.querySelectorAll("article").length === n, n);
  };

  // Lectura. Su barrio y su localidad están cerrados: se empieza por la ciudad. La pasarela
  // intenta colar lo de otra zona, y lo de una que no está en el catálogo.
  gateway.trick = [
    await post("Esto es de otro país", spain, "home", 1),
    await post("Esto no se sabe de dónde es", { id: "z_000000000000" }, "home", 1),
  ];
  await at({ zone: barrio.id });
  await count(20);
  await screen("Se habla en Bogotá");
  assert.equal(await page.getByText(/^Esto (es de otro país|no se sabe)/).count(), 0);
  assert.match(await list.getByRole("listitem").nth(0).innerText(), /Se fue la luz/);
  assert.match(await list.getByRole("listitem").nth(1).innerText(), /Suba[^]*Publica desde lejos/);
  assert.equal(await page.getByRole("radio").count(), 6);
  await press("Ver más");
  await count(27);
  assert.equal(await page.getByRole("button", { name: "Ver más" }).count(), 0);
  gateway.trick = [];
  console.log("✔ feed por páginas, sin lo que no es de la zona");

  await page.getByRole("radio", { name: "Localidad" }).check();
  await heading("Se habla en Suba").waitFor();
  await count(1);
  await press("Ver otra zona");
  await page.getByRole("link", { name: "OpenStreetMap" }).waitFor();
  await page.getByLabel("Buscar por nombre").fill("españa");
  await page.getByRole("button", { name: /^España País/ }).click();
  await page.getByText("Todavía no hay publicaciones aquí").waitFor();
  await screen("Se habla en España");
  assert.equal(await page.getByRole("radio").count(), 3);
  await press("Volver a mi zona");
  await page.getByRole("radio", { name: "Ciudad" }).check();
  await count(20);
  console.log("✔ cambiar de escala y de zona");

  // Escritura.
  await press("Publicar");
  await screen("Nueva publicación");
  await page.getByText("Se publica en Bogotá", { exact: true }).waitFor();
  await page.getByText("En Suba todavía hay poca gente").waitFor();
  const send = page.getByRole("main").getByRole("button", { name: "Publicar", exact: true });
  assert.ok(await send.isDisabled());
  const text = page.getByLabel("¿Qué está pasando?");
  await text.fill("👨‍👩‍👧".repeat(501));
  await page.getByText("Sobran 1").waitFor();
  assert.ok(await send.isDisabled());
  // La «é» en dos piezas, como la escriben algunos teclados: se publica en una.
  await text.fill("  Cafe\u0301 en la esquina ");
  await page.getByText("18 de 500").waitFor();

  const photo = await page.evaluate(async () => {
    const canvas = Object.assign(document.createElement("canvas"), { width: 60, height: 40 });
    canvas.getContext("2d").fillRect(0, 0, 30, 40);
    const blob = await new Promise((resolve) => canvas.toBlob(resolve, "image/png"));
    return [...new Uint8Array(await blob.arrayBuffer())];
  });
  const picture = { name: "foto.png", mimeType: "image/png", buffer: Buffer.from(photo) };
  const broken = { name: "rota.png", mimeType: "image/png", buffer: Buffer.from("no") };
  await page.locator("input[type=file]").setInputFiles([picture, broken, picture]);
  await page.getByRole("alert").filter({ hasText: "No se pudo abrir esa foto" }).waitFor();
  assert.equal(await page.getByRole("list", { name: "Tus fotos" }).getByRole("img").count(), 2);
  await press("Quitar la foto 2");
  await screen("Nueva publicación", { arriving: false });

  // Irse y volver no pierde lo escrito.
  await page.getByRole("link", { name: "Inicio" }).click();
  await heading("Se habla en Bogotá").waitFor();
  await page.goBack();
  assert.match(await text.inputValue(), /esquina/);

  // Se guardó, pero la respuesta no llegó: repetir manda lo mismo.
  gateway.fail = (res) => res.destroy();
  await send.click();
  await page.getByRole("alert").filter({ hasText: "No hay conexión con Social" }).waitFor();
  gateway.fail = undefined;
  await send.click();
  await heading("Se habla en Bogotá").waitFor();
  const [grant, first, ...again] = gateway.received;
  assert.equal(grant.kind, "device.grant");
  // El propio navegador también puede reintentar por su cuenta.
  assert.ok(again.length > 0 && again.every(({ id }) => id === first.id));
  assert.deepEqual(
    { ...first.content, media: first.content.media.length },
    { text: "Café en la esquina", lang: "es", zone: { id: bogota.id, mode: "home" }, media: 1 },
  );
  const mine = list.getByRole("listitem").nth(0);
  assert.match(await mine.innerText(), /Tú[^]*Café en la esquina/);
  await mine.getByRole("img", { name: "Foto 1 de 1" }).waitFor();
  await page.getByText("Tu publicación ya está en Social").waitFor({ state: "attached" });
  await screen("Se habla en Bogotá");
  console.log("✔ publicar con foto, sin duplicar tras un corte");

  // Desde otra zona, y desde donde está.
  const publishFrom = async (words, choose) => {
    await press("Publicar");
    await text.fill(words);
    await press("Cambiar la zona");
    await choose();
    await send.click();
    await list.getByText(words).waitFor();
    return gateway.received.at(-1).content.zone;
  };
  const afar = await publishFrom("Hola, Madrid", async () => {
    await page.getByLabel("Buscar por nombre").fill("españa");
    await page.getByRole("button", { name: /^España País/ }).click();
    await page.getByText("Se verá que publicas desde lejos").waitFor();
  });
  assert.deepEqual(afar, { id: spain.id, mode: "remote" });
  await heading("Se habla en España").waitFor();

  open.push(usaquen.id);
  await at({ zone: suba.id });
  await heading("Se habla en Bogotá").waitFor();
  const live = await publishFrom("Aquí mismo", async () => {
    await press("Usar donde estoy ahora");
    await page.getByRole("alert").filter({ hasText: "No diste permiso" }).waitFor();
    await context.grantPermissions(["geolocation"]);
    const here = { latitude: 4.7012345, longitude: -74.0312345 };
    await context.setGeolocation({ ...here, accuracy: 5000 });
    await press("Usar donde estoy ahora");
    await page.getByRole("alert").filter({ hasText: "no sabe bien dónde está" }).waitFor();
    await context.setGeolocation({ ...here, accuracy: 40 });
    await press("Usar donde estoy ahora");
    await page.getByText("Se publica en Usaquén", { exact: true }).waitFor();
  });
  assert.deepEqual(live, { id: usaquen.id, mode: "live" });
  console.log("✔ publicar desde lejos y desde donde se está");

  // Lo que esta cuenta todavía no puede hacer.
  await at({ zone: suba.id, level: "1", from: "3600" });
  await press("Publicar");
  await page.getByText("Podrás publicar desde el").waitFor();
  assert.equal(await page.getByRole("button", { name: "Añadir fotos" }).count(), 0);
  await text.fill("Aún no");
  assert.ok(await send.isDisabled());
  await page.getByRole("link", { name: "Tu cuenta" }).click();
  await screen("Tu cuenta");
  console.log("✔ cuenta nueva, y la pantalla de la cuenta");

  for (const sent of [...traffic, ...requests.map((r) => JSON.stringify(r))]) {
    assert.ok(!/7012345|0312345/.test(sent), "salió una coordenada");
  }
  assert.deepEqual(foreign, [], "la página pide algo a otro servidor (I-6)");
  assert.deepEqual(errors, []);
  console.log("✔ la ubicación no sale del equipo, y nada de terceros");
} finally {
  await browser.close();
  await server.close();
}
