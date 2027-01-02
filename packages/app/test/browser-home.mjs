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

import { AccountSecret, initCore, verifyEnvelope } from "../../core/src/index.ts";
import { createKeyring } from "../src/keyring.ts";
import { fakeNode } from "./list-app.mjs";
import { person as invent, proofsOf } from "./people.ts";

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

/** Los comprobantes de todos los que publican, y los de los navegadores de la página. */
const proofs = proofsOf();
/** Alguien que ya está en la lista. */
async function person() {
  const { keyring, grant, entry } = await invent();
  proofs.grants.push(grant);
  proofs.entries.push(entry);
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
const gateway = {
  trick: [],
  forged: [],
  fail: undefined,
  refuse: undefined,
  received: [],
  reads: 0,
};
/** Lápidas por publicación, «me gusta», republicaciones y perfiles. */
const graves = new Map();
/** Los `mod.action` de lo que falta, y de las cuentas suspendidas. */
const moderated = new Map();
const likes = new Map();
const reposts = new Map();
/** Republicaciones de otras personas. */
const shared = [];
const profiles = new Map();
/** Permisos de otros navegadores de la cuenta de la página. */
const permissions = [];
/** Cada cambio de a quién se sigue, y a quién se sigue ahora. */
const follows = new Set();

const parse = (text) => JSON.parse(text);
const find = (id) => events.find((e) => parse(e).id === id);
const answersTo = (id) => events.filter((e) => parse(e).content.reply_to === id);
/** Lo que acompaña a unas publicaciones. */
const around = (page) => ({
  posts: page.map((e) => {
    const { id } = parse(e);
    return {
      id,
      replies: answersTo(id).length,
      reposts: [...reposts.values()].filter((r) => r.target === id).length,
      likes: [...likes.values()].filter((l) => l === id).length,
    };
  }),
  authors: [...new Set(page.map((e) => parse(e).account))].flatMap((a) => profiles.get(a) ?? []),
  proofs,
});

function threadOf(id, cursor) {
  const path = [];
  const deleted = [...gateway.forged];
  const taken = gateway.taken === undefined ? [] : [gateway.taken];
  for (let at = id; at !== undefined;) {
    const event = find(at);
    if (event === undefined) {
      if (graves.has(at)) deleted.push(graves.get(at));
      if (moderated.has(at)) taken.push(moderated.get(at));
      break;
    }
    path.unshift(event);
    at = parse(event).content.reply_to;
  }
  const below = (of) => answersTo(of).flatMap((e) => [e, ...below(parse(e).id)]);
  const all = below(id).sort((a, b) => parse(a).created_at - parse(b).created_at);
  const replies = all.slice(cursor, cursor + 50);
  const page = [...(cursor === 0 ? path : []), ...replies, ...(cursor === 0 ? gateway.trick : [])];
  return {
    path: cursor === 0 ? path : [],
    replies: page.filter((e) => !path.includes(e)),
    deleted,
    moderated: taken,
    ...around(page),
    ...(cursor + 50 < all.length ? { next: String(cursor + 50) } : {}),
  };
}

/** Aplica lo que cambia otra cosa. Devuelve si se aceptó. */
function apply({ kind, id, account, content }, text) {
  const { target, value, target_account: followed } = content;
  if (kind === "follow.set") {
    if (value) follows.add(followed);
    else follows.delete(followed);
    return true;
  }
  if (kind === "account.profile") profiles.set(account, text);
  if (!["reaction.set", "post.repost", "post.delete"].includes(kind)) return true;
  if (kind === "post.delete" && reposts.delete(target)) return true;
  if (find(target) === undefined) return false;
  if (kind === "reaction.set") {
    if (value === "like") likes.set(`yo ${target}`, target);
    else likes.delete(`yo ${target}`);
  } else if (kind === "post.repost") reposts.set(id, { id, target });
  else {
    events.splice(events.indexOf(find(target)), 1);
    graves.set(target, text);
  }
  return true;
}

/** Lo que publican y republican unas cuentas. */
function timeline(accounts, url) {
  const from = Number(url.searchParams.get("cursor") ?? 0);
  const limit = Number(url.searchParams.get("limit"));
  const all = [...events, ...shared]
    .filter((e) => accounts.includes(parse(e).account) && !parse(e).content.root)
    .sort((a, b) => parse(b).created_at - parse(a).created_at);
  const page = [...(from === 0 ? gateway.trick : []), ...all.slice(from, from + limit)];
  const reposted = page.flatMap((e) => find(parse(e).content.target) ?? []);
  const next = from + limit < all.length ? { next: String(from + limit) } : {};
  return { events: page, reposted, ...around([...page, ...reposted]), ...next };
}

/** Comprueba para qué es el permiso. */
function allowed(req, purpose) {
  const permission = verifyEnvelope(req.headers.authorization.replace("Social ", ""));
  assert.equal(parse(permission).content.purpose, purpose);
}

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
      .filter((e) => parse(e).content.root === undefined)
      .filter((e) => ladder(JSON.parse(e).content.zone.id).includes(zone))
      .sort((a, b) => JSON.parse(b).created_at - JSON.parse(a).created_at);
    const page = [...(from === 0 ? gateway.trick : []), ...inside.slice(from, from + limit)];
    const next = from + limit < inside.length ? { next: String(from + limit) } : {};
    return json(res, 200, { events: page, ...around(page), ...next });
  }
  const thread = /^\/v1\/events\/([0-9a-f]{64})\/thread$/.exec(url.pathname)?.[1];
  if (thread !== undefined) {
    return json(res, 200, threadOf(thread, Number(url.searchParams.get("cursor") ?? 0)));
  }
  if (url.pathname === "/v1/mine") {
    allowed(req, "read_mine");
    gateway.reads += 1;
    return json(res, 200, { likes: [...likes.values()], reposts: [...reposts.values()] });
  }
  if (url.pathname === "/v1/following") {
    allowed(req, "read_following");
    return json(res, 200, { accounts: [...follows] });
  }
  if (url.pathname === "/v1/feed/following") {
    allowed(req, "read_following_feed");
    return json(res, 200, timeline([...follows], url));
  }
  if (url.pathname.endsWith("/devices")) {
    const sent = gateway.received
      .filter((e) => e.kind === "device.grant" || e.kind === "device.revoke")
      .map((e) => JSON.stringify(e));
    return json(res, 200, { events: [...new Set([...permissions, ...sent])] });
  }
  const [, who, what] = /^\/v1\/accounts\/([0-9a-f]{64})(\/events)?$/.exec(url.pathname) ?? [];
  if (who !== undefined) {
    const known = [...events, ...gateway.received.map((e) => JSON.stringify(e))];
    if (!known.some((e) => parse(e).account === who)) {
      return json(res, 404, { error: { code: "E_NOT_FOUND" } });
    }
    if (what !== undefined) return json(res, 200, timeline([who], url));
    const profile = profiles.get(who);
    const followers = follows.has(who) ? 8 : 7;
    const suspended = moderated.get(who);
    return json(res, 200, { followers, profile, suspended, proofs });
  }
  if (url.pathname === "/v1/events" || url.pathname === "/v1/prueba") {
    const chunks = [];
    for await (const chunk of req) chunks.push(chunk);
    const text = Buffer.concat(chunks).toString();
    if (url.pathname === "/v1/prueba") {
      proofs.entries.push(text);
      return json(res, 200, {});
    }
    const event = JSON.parse(verifyEnvelope(text));
    gateway.received.push(event);
    if (event.kind === "device.grant") proofs.grants.push(text);
    if (gateway.early && event.kind === "account.profile") {
      return json(res, 400, { error: { code: "E_CLOCK_SKEW" } });
    }
    if (event.kind === "device.revoke" && gateway.revoking !== undefined) {
      return json(res, 400, { error: { code: gateway.revoking } });
    }
    if (event.kind === gateway.refuse) return json(res, 503, { error: { code: "E_UNAVAILABLE" } });
    if (!apply(event, text)) return json(res, 422, { error: { code: "E_TARGET_UNKNOWN" } });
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
    // Con la página entera a la vista, la barra de abajo no tapa a medias ningún botón.
    const [scroll, tall] = await page.evaluate(() => [
      window.scrollY,
      document.documentElement.scrollHeight,
    ]);
    await page.setViewportSize({ width: 320, height: Math.max(700, tall) });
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
    await page.setViewportSize({ width: 320, height: 700 });
    await page.evaluate((y) => window.scrollTo(0, y), scroll);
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

  // La conversación. Ana tiene nombre y foto, y alguien intenta colar otra conversación.
  const say = async (who, text, ago, content = {}, zone = bogota) => {
    const signed = await who.sign({
      kind: "post.create",
      created_at: start - ago,
      tags: [],
      content: { text, lang: "es", zone: { id: zone.id, mode: "home" }, ...content },
    });
    events.push(signed);
    return JSON.parse(signed).id;
  };
  const reply = (to, root) => ({ reply_to: to, root });
  const ana = await person();
  const avatar = first.content.media[0];
  const named = await ana.sign({
    kind: "account.profile",
    created_at: start,
    tags: [],
    content: { name: "Ana", bio: "", avatar },
  });
  profiles.set(JSON.parse(named).account, named);
  const question = await say(ana, "¿A qué hora vuelve la luz?", 90);
  const early = await say(someone, "Dicen que a las seis", 80, reply(question, question));
  await say(ana, "Gracias por avisar", 70, reply(early, question));
  await say(someone, "Suerte desde lejos", 60, reply(question, question), spain);
  const elsewhere = await say(someone, "Otra cosa", 9_000);
  const smuggled = await say(someone, "Colada de otra", 50, reply(elsewhere, elsewhere));
  gateway.trick = [find(smuggled)];
  // Una lápida auténtica, pero de otra cuenta: la publicación sigue ahí.
  const content = { target: question };
  gateway.forged = [
    await someone.sign({ kind: "post.delete", created_at: start, tags: [], content }),
  ];
  await page.getByRole("link", { name: "Tu cuenta" }).click();
  await page.getByRole("link", { name: "Inicio" }).click();
  await list.getByText("vuelve la luz").waitFor();
  assert.equal(await list.getByText("Dicen que a las seis").count(), 0, "una respuesta en el feed");
  const row = list.getByRole("listitem").filter({ hasText: "vuelve la luz" });
  assert.match(await row.innerText(), /Ana/);
  await row.locator('img[alt=""]').waitFor();

  // Me gusta y republicar, desde la lista. Si la pasarela no puede, se deshace.
  const toggle = (scope, name) => scope.getByRole("button", { name });
  const sentOf = (kind) => gateway.received.filter((e) => e.kind === kind);
  gateway.refuse = "reaction.set";
  await toggle(row, "Me gusta, 0").click();
  await page.getByRole("alert").filter({ hasText: "Algo salió mal" }).waitFor();
  assert.equal(await toggle(row, "Me gusta, 0").getAttribute("aria-pressed"), "false");
  await press("Cerrar");
  gateway.refuse = undefined;
  for (const name of ["Me gusta, 0", "Me gusta, 1", "Me gusta, 0"]) {
    const before = sentOf("reaction.set").length;
    const answered = page.waitForResponse((r) => r.url().endsWith("/v1/events"));
    await toggle(row, name).click();
    await answered;
    await page.waitForTimeout(50);
    assert.equal(sentOf("reaction.set").length, before + 1);
  }
  const times = sentOf("reaction.set").map((e) => e.created_at);
  assert.ok(
    times.every((t, i) => i === 0 || t > times[i - 1]),
    "dos cambios de la misma hora",
  );
  await toggle(row, "Republicar, 0").click();
  await toggle(row, "Republicar, 1").waitFor();
  console.log("✔ me gusta y republicar, y se deshace si falla");

  await page.evaluate(() => window.scrollTo(0, 400));
  await page.waitForTimeout(100);
  const height = await page.evaluate(() => window.scrollY);
  const opener = row.getByRole("link", { name: /^Abrir la conversación/ });
  await opener.evaluate((link) => link.click());
  await screen("Conversación");
  const answers = page.getByRole("list", { name: "Respuestas" });
  const main = page.getByRole("main");
  await answers.getByText("Suerte desde lejos").waitFor();
  assert.deepEqual(
    (await answers.locator("p[lang]").allInnerTexts()).map((t) => t.trim()),
    ["Dicen que a las seis", "Gracias por avisar", "Suerte desde lejos"],
  );
  assert.equal(await page.getByText("Colada de otra").count(), 0);
  assert.match(await answers.getByRole("listitem").nth(1).innerText(), /Responde a Cuenta/);
  assert.match(await answers.getByRole("listitem").nth(2).innerText(), /Publica desde lejos/);
  gateway.trick = [];
  await page.goBack();
  await heading("Se habla en Bogotá").waitFor();
  await page.waitForTimeout(100);
  assert.equal(await page.evaluate(() => window.scrollY), height, "se perdió la altura");
  assert.ok(await opener.evaluate((link) => link === document.activeElement), "se perdió el foco");
  await opener.evaluate((link) => link.click());

  // Responder a la primera y a otra respuesta.
  await answers.getByText("Suerte desde lejos").waitFor();
  const box = main.getByRole("textbox");
  await main.getByLabel("Responde a Ana").fill("Yo tampoco tengo");
  await page.goBack();
  await heading("Se habla en Bogotá").waitFor();
  await page.goForward();
  await answers.getByText("Suerte desde lejos").waitFor();
  assert.equal(await box.inputValue(), "Yo tampoco tengo", "se perdió lo escrito");
  await press("Enviar");
  await answers.getByText("Yo tampoco tengo").waitFor();
  const sent = gateway.received.at(-1);
  assert.deepEqual(
    [sent.content.reply_to, sent.content.root, sent.content.zone.id],
    [question, question, bogota.id],
  );
  await answers
    .getByRole("listitem")
    .nth(0)
    .getByRole("button", { name: /^Responder/ })
    .click();
  assert.ok(await box.evaluate((b) => b === document.activeElement));
  await main.getByLabel(/^Responde a Cuenta/).fill("¿Seguro?");
  await screen("Conversación", { arriving: false });
  await press("Enviar");
  await answers.getByText("¿Seguro?").waitFor();
  assert.equal(gateway.received.at(-1).content.reply_to, early);
  await main.getByRole("button", { name: "Responder, 3" }).waitFor();
  console.log("✔ leer una conversación y responder");

  // Borrar lo propio: pregunta antes, y lo de los demás no se puede.
  const own = answers.getByRole("listitem").filter({ hasText: "Yo tampoco tengo" });
  assert.equal(await main.getByRole("button", { name: "Borrar", exact: true }).count(), 2);
  await own.getByRole("button", { name: "Borrar" }).click();
  await own.getByText("esa copia no se puede borrar").waitFor();
  await screen("Conversación", { arriving: false });
  await press("Cancelar");
  assert.equal(sentOf("post.delete").length, 0);
  await own.getByRole("button", { name: "Borrar" }).click();
  await own.getByRole("button", { name: "Borrar" }).last().click();
  await own.waitFor({ state: "detached" });
  assert.equal(sentOf("post.delete").at(-1).content.target, sent.id);
  await main.getByRole("button", { name: "Responder, 2" }).first().waitFor();

  gateway.forged = [];

  // Alguien borra la suya: queda el aviso, y las respuestas de los demás.
  const grave = await ana.sign({
    kind: "post.delete",
    created_at: start,
    tags: [],
    content: { target: question },
  });
  apply(JSON.parse(grave), grave);
  await page.evaluate((id) => (location.hash = `#p/${id}`), early);
  await page.getByText("Su autor borró esta publicación").waitFor();
  await answers.getByText("Dicen que a las seis").waitFor();
  assert.equal(await page.getByText("vuelve la luz").locator("visible=true").count(), 0);
  await screen("Conversación");
  await page.evaluate((id) => (location.hash = `#p/${id}`), "0".repeat(64));
  await page.getByText("Esta publicación no se pudo cargar").waitFor();
  console.log("✔ borrar, y lo que queda de una conversación borrada");

  // Al abrir la app otra vez se sabe lo que ya se hizo.
  const kept = await say(ana, "Buenos días a todos", 40);
  likes.set("yo", kept);
  reposts.set("f".repeat(64), { id: "f".repeat(64), target: kept });
  await at({ zone: barrio.id });
  const again2 = list.getByRole("listitem").filter({ hasText: "Buenos días a todos" });
  await again2.locator("button[aria-pressed=true]").nth(1).waitFor();
  await toggle(again2, "Republicar, 1").click();
  await toggle(again2, "Republicar, 0").waitFor();
  await page.waitForTimeout(200);
  assert.equal(sentOf("post.delete").at(-1).content.target, "f".repeat(64));
  console.log("✔ recuerda lo hecho desde otro navegador");

  // El perfil de otra persona. La pasarela intenta colar lo de alguien más.
  const anaId = JSON.parse(named).account;
  for (let i = 0; i < 25; i++) await say(ana, `Diario ${i}`, 5_000 + i);
  shared.push(
    await ana.sign({
      kind: "post.repost",
      created_at: start - 30,
      tags: [],
      content: { target: elsewhere },
    }),
  );
  await again2.getByRole("link", { name: "Ana" }).click();
  await list.getByText("Buenos días a todos").waitFor();
  await screen("Ana");
  assert.match(await list.getByRole("listitem").nth(0).innerText(), /Ana republicó[^]*Otra cosa/);
  await page.getByText("7 seguidores").waitFor();
  await page.getByText(/^Código de la cuenta/).click();
  await page.getByText(anaId.match(/.{4}/g).join(" ")).waitFor();
  await screen("Ana", { arriving: false });
  await page.getByText(/^Código de la cuenta/).click();

  // Al volver de una conversación, la lista sigue como estaba y no se pide otra vez.
  await press("Ver más");
  const oldest = list.getByRole("listitem").filter({ hasText: "Diario 24" });
  await oldest.scrollIntoViewIfNeeded();
  await page.waitForTimeout(100);
  const deep = await page.evaluate(() => window.scrollY);
  await oldest.getByRole("link", { name: /^Abrir la conversación/ }).evaluate((a) => a.click());
  await heading("Conversación").waitFor();
  await press("Volver");
  await heading("Ana").waitFor();
  await page.waitForTimeout(200);
  assert.ok(Math.abs((await page.evaluate(() => window.scrollY)) - deep) < 60, "la altura");
  assert.match(await page.evaluate(() => document.activeElement.ariaLabel), /^Abrir la conv/);

  // Seguir: si falla se deshace.
  gateway.refuse = "follow.set";
  await press("Seguir");
  await page.getByRole("alert").filter({ hasText: "Algo salió mal" }).waitFor();
  await page.getByText("7 seguidores").waitFor();
  gateway.refuse = undefined;
  await press("Seguir");
  await page.getByText("8 seguidores").waitFor();
  await page.getByRole("button", { name: "Dejar de seguir" }).waitFor();
  assert.deepEqual(sentOf("follow.set").at(-1).content, { target_account: anaId, value: true });
  await page.evaluate((id) => (location.hash = `#c/${id}`), "0".repeat(64));
  await page.getByText("No encontramos esta cuenta").waitFor();

  gateway.trick = [await post("No me sigues", bogota, "home", 1)];
  await page.getByRole("link", { name: "Inicio" }).click();
  await page.getByRole("link", { name: "Siguiendo" }).click();
  await list.getByText("Buenos días a todos").waitFor();
  await screen("Siguiendo");
  assert.equal(await page.getByText("No me sigues").locator("visible=true").count(), 0);
  gateway.trick = [];
  await list.getByRole("link", { name: "Ana" }).nth(1).click();
  await press("Dejar de seguir");
  await page.getByText("7 seguidores").waitFor();
  await press("Volver");
  await press("Actualizar");
  await page.getByText("Aquí verás lo que publica la gente que sigues").waitFor();
  console.log("✔ ver un perfil, seguir y leer a quien se sigue");

  // El perfil propio.
  await page.getByRole("link", { name: "Tu cuenta" }).click();
  await press("Editar perfil");
  await screen("Editar perfil");
  const save = page.getByRole("button", { name: "Guardar" });
  assert.ok(await save.isDisabled());
  await page.getByLabel("Nombre").fill("x".repeat(51));
  await page.getByText("Sobran 1").waitFor();
  assert.ok(await save.isDisabled());
  await page.getByLabel("Nombre").fill(" Lucía ");
  await page.getByLabel("Descripción").fill("Vecina");
  await page.locator("input[type=file]").setInputFiles([broken]);
  await page.getByRole("alert").filter({ hasText: "No se pudo abrir esa foto" }).waitFor();
  await page.locator("input[type=file]").setInputFiles([picture]);
  await page.getByRole("button", { name: "Cambiar la foto" }).waitFor();
  const shape = await page.locator("form img").evaluate(async (img) => {
    await img.decode();
    return [img.naturalWidth, img.naturalHeight];
  });
  assert.deepEqual(shape, [40, 40]);
  await screen("Editar perfil", { arriving: false });
  await save.click();
  await screen("Lucía");
  const first1 = sentOf("account.profile").at(-1);
  assert.equal(first1.content.name, "Lucía");
  assert.equal(first1.content.bio, "Vecina");
  await page.getByText("Vecina", { exact: true }).waitFor();
  await list.getByText("Café en la esquina").waitFor();
  await press("Editar perfil");
  await press("Quitar la foto");
  await page.getByLabel("Descripción").fill("");
  await save.click();
  await heading("Lucía").waitFor();
  const last = sentOf("account.profile").at(-1);
  assert.deepEqual(last.content, { name: "Lucía" });
  assert.ok(last.created_at > first1.created_at);
  await page.getByRole("link", { name: "Ajustes" }).click();
  await screen("Ajustes");
  await press("Volver");
  await heading("Lucía").waitFor();
  await page.getByRole("link", { name: "Inicio" }).click();
  console.log("✔ ponerse nombre y foto");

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

  // Silenciar: fuera de las listas, pero no de las conversaciones ni de su perfil.
  const eva = await person();
  const evaId = (await eva.status()).account;
  const rude = await say(eva, "Compren mis cosas", 20);
  const answer = await say(eva, "Respuesta de Eva", 19, reply(kept, kept));
  await say(someone, "Le contesto a Eva", 18, reply(answer, kept));
  shared.push(
    await ana.sign({
      kind: "post.repost",
      created_at: start - 10,
      tags: [],
      content: { target: rude },
    }),
  );
  const eva8 = `Cuenta ${evaId.slice(0, 8)}`;
  const visible = (words) => page.getByText(words).locator("visible=true");
  const goTo = (hash) => page.evaluate((h) => (location.hash = h), hash);
  const leaked = () =>
    traffic.filter((sent) => sent.includes("/v1/") && sent.includes(evaId)).length;
  await at({ zone: suba.id, inviter: evaId });
  const evas = list.getByRole("listitem").filter({ hasText: "Compren mis cosas" });
  await evas.waitFor();
  // Quien invitó: se enseña el código y no se pregunta nada de esa cuenta a la pasarela.
  await page.getByRole("heading", { name: "¿Quieres seguir a quien te invitó?" }).waitFor();
  await screen("Se habla en Bogotá");
  assert.equal(leaked(), 0, "la pasarela supo quién invitó");
  await press("Seguir");
  await page.getByText("¿Quieres seguir a quien te invitó?").waitFor({ state: "detached" });
  await page.waitForTimeout(200);
  assert.deepEqual(sentOf("follow.set").at(-1).content, { target_account: evaId, value: true });
  console.log("✔ seguir a quien invitó");

  const more = evas.getByRole("button", { name: "Más opciones" });
  await more.click();
  await screen("Se habla en Bogotá", { arriving: false });
  await evas.getByRole("button", { name: "Cerrar" }).click();
  assert.ok(await more.evaluate((b) => b === document.activeElement), "se perdió el foco");
  await more.click();
  const quiet = traffic.length;
  await press("Silenciar");
  await evas.waitFor({ state: "detached" });
  const said = page.getByText(`${eva8} ya no saldrá en tus listas.`);
  assert.ok(await said.evaluate((p) => p === document.activeElement));
  await screen("Se habla en Bogotá", { arriving: false });
  await press("Deshacer");
  await evas.waitFor();
  await more.click();
  await press("Silenciar");
  await evas.waitFor({ state: "detached" });
  assert.equal(traffic.length, quiet, "silenciar salió del navegador");
  await goTo(`#c/${anaId}`);
  await heading("Ana").waitFor();
  await list.getByText("Diario 0").waitFor();
  assert.equal(await visible("Compren mis cosas").count(), 0, "republicada por otra persona");
  await goTo(`#p/${kept}`);
  await answers.getByText("Respuesta de Eva").waitFor();
  await goTo(`#c/${evaId}`);
  await page.getByText("Silenciaste a esta cuenta").waitFor();
  await list.getByText("Compren mis cosas").waitFor();
  await screen(eva8);

  // Bloquear: en ningún sitio, y deja de seguirse.
  await page.getByRole("button", { name: "Más opciones" }).first().click();
  await screen(eva8, { arriving: false });
  await press("Bloquear");
  await page.getByText("Bloqueaste a esta cuenta").waitFor();
  assert.equal(await visible("Compren mis cosas").count(), 0);
  await page.waitForTimeout(200);
  assert.deepEqual(sentOf("follow.set").at(-1).content, { target_account: evaId, value: false });
  await screen(eva8, { arriving: false });
  await goTo(`#p/${kept}`);
  await answers.getByText("Le contesto a Eva").waitFor();
  assert.equal(await visible("Respuesta de Eva").count(), 0);
  await page.getByText("Responde a alguien que bloqueaste").waitFor();
  await context.grantPermissions(["clipboard-read", "clipboard-write"], { origin });
  await press("Copiar enlace");
  await page.getByText("Enlace copiado.").waitFor();
  assert.equal(await page.evaluate(() => navigator.clipboard.readText()), `${origin}/p/${kept}`);
  await goTo(`#p/${rude}`);
  await page.getByText("Bloqueaste a quien publicó esto").waitFor();
  assert.equal(await main.locator("visible=true").getByRole("textbox").count(), 0);
  // Sigue así al abrir otra vez, y se puede quitar.
  await at({ zone: suba.id });
  await list.getByText("Buenos días a todos").waitFor();
  assert.equal(await visible("Compren mis cosas").count(), 0);
  await goTo("#ajustes");
  await screen("Ajustes");
  await page.getByRole("link", { name: "Personas silenciadas y bloqueadas" }).click();
  await screen("Personas silenciadas y bloqueadas");
  await page.getByText(/^Bloqueada\. Código/).waitFor();
  await press(`Volver a ver a ${eva8}`);
  await page.getByText("No has silenciado ni bloqueado a nadie").waitFor();
  await page.getByRole("link", { name: "Inicio" }).click();
  await evas.waitFor();
  console.log("✔ silenciar y bloquear, sin que la pasarela lo sepa");

  // Reportar una publicación y una cuenta.
  await more.click();
  await press("Reportar");
  const report = page.getByRole("button", { name: "Enviar el reporte" });
  assert.ok(await report.isDisabled());
  await page.getByLabel("Es una estafa").check();
  await page.getByLabel("¿Quieres contar algo más?").fill("x".repeat(501));
  assert.ok(await report.isDisabled());
  await page.getByLabel("¿Quieres contar algo más?").fill(" Pide plata ");
  await screen("Se habla en Bogotá", { arriving: false });
  gateway.refuse = "report.create";
  await report.click();
  await page.getByRole("alert").filter({ hasText: "Algo salió mal" }).waitFor();
  gateway.refuse = undefined;
  await report.click();
  await page.getByText("Recibimos tu reporte").waitFor();
  assert.deepEqual(sentOf("report.create").at(-1).content, {
    target: rude,
    reason: "scam",
    note: "Pide plata",
  });
  await screen("Se habla en Bogotá", { arriving: false });
  await press("Cerrar");
  await goTo(`#c/${evaId}`);
  await heading(eva8).waitFor();
  await page.getByRole("button", { name: "Más opciones" }).first().click();
  await press("Reportar");
  await page.getByLabel("Se hace pasar por otra persona").check();
  await report.click();
  await page.getByText("Recibimos tu reporte").waitFor();
  assert.deepEqual(sentOf("report.create").at(-1).content, {
    target: evaId,
    reason: "impersonation",
  });
  console.log("✔ reportar una publicación y una cuenta");

  // Lo que quitó la moderación: queda el hueco, con su motivo.
  const operator = AccountSecret.generate();
  const act = (target, action, reason) =>
    moderated.set(target, operator.moderate(target, action, reason, start));
  const taken = await say(eva, "Esto se va a quitar", 18);
  await say(ana, "Sigue aquí la respuesta", 17, reply(taken, taken));
  events.splice(events.indexOf(find(taken)), 1);
  for (const [action, words] of [
    ["hide", "Oculta por moderación. Motivo: Es una estafa."],
    ["remove", "Retirada por moderación. Motivo: Es una estafa."],
  ]) {
    act(taken, action, "scam");
    await goTo(`#p/${taken}`);
    await page.getByText(words).waitFor();
    await answers.getByText("Sigue aquí la respuesta").waitFor();
    await screen("Conversación");
    // Al abrir la app otra vez, no como estaba.
    await at({ zone: suba.id });
  }
  // Una publicación que sí llega no se tapa porque la pasarela diga que la quitó alguien.
  gateway.taken = operator.moderate(kept, "remove", "spam", start);
  await goTo(`#p/${kept}`);
  await main.getByText("Buenos días a todos").first().waitFor();
  assert.equal(await visible("Retirada por moderación").count(), 0);
  gateway.taken = undefined;
  // Una cuenta suspendida.
  act(evaId, "suspend", "spam");
  await goTo(`#c/${evaId}`);
  await page.getByText(/^Moderación suspendió esta cuenta hasta el .*Motivo: Publicidad/).waitFor();
  await list.getByText("Compren mis cosas").waitFor();
  await screen(eva8);
  const me = sentOf("account.profile").at(-1).account;
  act(me, "suspend", "other");
  await goTo("#cuenta");
  await page.getByText(/^Moderación suspendió tu cuenta hasta el/).waitFor();
  await screen("Lucía");
  moderated.delete(me);
  operator.free();
  console.log("✔ lo que quitó la moderación, y las cuentas suspendidas");

  // Cambiar de zona, una vez cada 7 días.
  await goTo("#ajustes");
  await page.getByRole("link", { name: "Cambiar de zona" }).click();
  await screen("Cambiar de zona");
  await page.getByLabel("Buscar por nombre").fill("usaquén");
  await page.getByRole("button", { name: /^Usaquén Localidad/ }).click();
  await press("Usar Usaquén");
  await heading("Ajustes").waitFor();
  await page.getByText("Hablas desde Usaquén").waitFor();
  await page.getByRole("link", { name: "Cambiar de zona" }).click();
  await page.getByText("Podrás cambiarla otra vez el").waitFor();
  await screen("Cambiar de zona");
  await page.getByRole("link", { name: "Inicio" }).click();
  await heading("Se habla en Usaquén").waitFor();
  console.log("✔ cambiar de zona");

  // Otro navegador de la misma cuenta pierde el permiso.
  const words = await page.evaluate(() => sessionStorage.getItem("prueba"));
  const secret = AccountSecret.fromPhrase(words);
  const other = (await someone.status()).device;
  const until = start + 1_000_000;
  // Su último permiso lleva la hora adelantada: también tiene que quedar anulado.
  permissions.push(secret.grantDevice(other, start - 5_000, until, "Web"));
  permissions.push(secret.grantDevice(other, start + 300, until, "Web"));
  await goTo("#ajustes");
  await page.getByRole("link", { name: "Navegadores con permiso" }).click();
  await screen("Navegadores con permiso");
  assert.equal(
    await page.getByRole("list", { name: "Otros navegadores" }).getByRole("listitem").count(),
    1,
  );
  await press(`Quitar el permiso a ${other.slice(0, 8)}`);
  const phrase = page.getByLabel("Tus 24 palabras");
  const wrong = await createKeyring({ store: { load: async () => undefined } }).create();
  await phrase.fill(wrong.phrase("es"));
  await press("Quitar el permiso");
  await page.getByRole("alert").filter({ hasText: "Esas palabras son de otra cuenta" }).waitFor();
  assert.equal(await phrase.inputValue(), "", "las palabras se quedaron escritas");
  await screen("Navegadores con permiso", { arriving: false });
  for (const [code, said] of [
    ["E_CLOCK_SKEW", "con la hora adelantada"],
    ["E_ATTESTATION_MISSING", "Renuévala primero"],
  ]) {
    gateway.revoking = code;
    await phrase.fill(words);
    await press("Quitar el permiso");
    await page.getByRole("alert").filter({ hasText: said }).waitFor();
  }
  gateway.revoking = undefined;
  await phrase.fill(words);
  await press("Quitar el permiso");
  await page.getByText("Ese navegador ya no puede publicar").waitFor();
  const revoked = sentOf("device.revoke").at(-1);
  assert.equal(revoked.content.device, other);
  assert.ok(revoked.created_at >= start + 300);
  await page.getByRole("link", { name: "Inicio" }).click();
  await goTo("#ajustes/navegadores");
  await page.getByText("Solo este navegador puede publicar").waitFor();
  assert.ok(!traffic.some((sent) => sent.includes(words.split(" ").slice(0, 4).join(" "))));
  console.log("✔ quitar el permiso a otro navegador");

  // El último botón de cada lista se puede dejar libre de la barra de abajo.
  for (const hash of ["#inicio", `#c/${anaId}`, `#p/${kept}`, "#ajustes"]) {
    await goTo(hash);
    await page.waitForTimeout(300);
    const free = await page.evaluate(() => {
      window.scrollTo(0, document.documentElement.scrollHeight);
      const last = [...document.querySelectorAll("main:not([hidden]) :is(button, a, input)")]
        .filter((e) => e.checkVisibility())
        .at(-1);
      return (
        document.querySelector("nav").getBoundingClientRect().top -
        last.getBoundingClientRect().bottom
      );
    });
    assert.ok(free >= 0, `la barra tapa el último botón de ${hash}`);
  }
  console.log("✔ la barra de abajo no tapa nada");

  // El perfil anterior lleva la hora adelantada, y la pasarela no acepta el siguiente.
  const { account: meId } = sentOf("account.profile").at(-1);
  gateway.early = true;
  await goTo("#cuenta/editar");
  await page.getByLabel("Nombre").fill("Lucía B");
  await page.getByRole("button", { name: "Guardar" }).click();
  await page.getByRole("alert").filter({ hasText: "parece vieja" }).waitFor();
  const ahead = { name: "Lucía", bio: "" };
  const early1 = { kind: "account.profile", created_at: start + 5_000, tags: [], content: ahead };
  profiles.set(meId, await page.evaluate((draft) => globalThis.firmar(draft), early1));
  await page.getByRole("link", { name: "Inicio" }).click();
  await heading("Se habla en Usaquén").waitFor();
  await goTo("#cuenta/editar");
  await page.getByLabel("Nombre").fill("Lucía B");
  await page.getByRole("button", { name: "Guardar" }).click();
  await page.getByRole("alert").filter({ hasText: "con la hora adelantada" }).waitFor();
  gateway.early = false;
  secret.free();
  console.log("✔ un perfil con la hora adelantada se explica");

  // Lo que esta cuenta todavía no puede hacer.
  await at({ zone: suba.id, level: "1", from: "3600" });
  await press("Publicar");
  await page.getByText("Podrás publicar desde el").waitFor();
  assert.equal(await page.getByRole("button", { name: "Añadir fotos" }).count(), 0);
  await text.fill("Aún no");
  assert.ok(await send.isDisabled());
  await page.getByRole("link", { name: "Tu cuenta" }).click();
  await page.getByText("Podrás ponerte un nombre y seguir gente desde el").waitFor();
  assert.equal(await page.getByRole("button", { name: "Editar perfil" }).count(), 0);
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
