#!/usr/bin/env node
// El panel de moderación en un navegador de verdad (Chromium), con firmas de verdad y una pasarela
// de mentira. En cada pantalla: accesibilidad (axe, WCAG AA) y ancho de teléfono pequeño. Con
// SOCIAL_APP_SHOTS=<carpeta> guarda una captura de cada una.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import tailwindcss from "@tailwindcss/vite";
import { chromium } from "playwright";
import { createServer } from "vite";

import { cleanImage } from "../../core/src/images.ts";
import { initCore, verifyEnvelope } from "../../core/src/index.ts";
import { createKeyring } from "../src/keyring.ts";

const root = fileURLToPath(new URL("../../../", import.meta.url));
const wasm = new URL("../../core/src/generated/social_core_bg.wasm", import.meta.url);
await initCore(await readFile(wasm));
const AXE = createRequire(import.meta.url).resolve("axe-core/axe.min.js");
const shots = process.env["SOCIAL_APP_SHOTS"];
const start = Math.floor(Date.now() / 1000);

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
const parse = (text) => JSON.parse(text);
const sign = (who, kind, content, ago = 60) =>
  who.sign({ kind, created_at: start - ago, tags: [], content });
const say = (who, text, more = {}) =>
  sign(who, "post.create", {
    text,
    lang: "es",
    zone: { id: "z_000000000000", mode: "home" },
    ...more,
  });

// Un PNG de 1×1.
const photo = cleanImage(
  Buffer.from(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==",
    "base64",
  ),
);
const [eva, leo] = [await person(), await person()];
const scam = await say(eva, "Mándame plata y te la devuelvo doble", { media: [photo.cid] });
const rude = await say(leo, "Insulto inventado");
const fake = await sign(eva, "account.profile", { name: "Banco", bio: "Tu banco amigo" });
const evaId = parse(fake).account;

/** Lo que espera una decisión. */
const queue = new Map(
  [
    {
      target: parse(scam).id,
      post: scam,
      profile: fake,
      people: 3,
      reasons: { spam: 1, scam: 2 },
      notes: ["Me pidió plata", "<b>Ojo</b>"],
      since: start - 7200,
    },
    {
      target: evaId,
      profile: fake,
      people: 1,
      reasons: { impersonation: 1 },
      notes: [],
      since: start - 3600,
    },
    {
      target: parse(rude).id,
      post: rude,
      people: 1,
      reasons: { harassment: 1 },
      notes: [],
      since: start - 60,
    },
  ].map((item) => [item.target, item]),
);
const gateway = { operators: new Set(), received: [], actions: new Map(), more: 0 };

const json = (res, status, body) =>
  res.writeHead(status, { "content-type": "application/json" }).end(JSON.stringify(body));

/** La cuenta de un permiso, si es de quien modera y para esto. */
function allowed(req, res, purpose, nonce) {
  const permission = parse(verifyEnvelope(req.headers.authorization.replace("Social ", "")));
  assert.equal(permission.kind, "auth.request");
  assert.equal(permission.content.purpose, purpose);
  // Actuar lo firma la llave principal; leer, el navegador.
  assert.equal(permission.signer === permission.account, nonce !== undefined);
  if (nonce !== undefined) assert.equal(permission.content.nonce, nonce);
  if (gateway.operators.has(permission.account)) return true;
  json(res, 401, { error: { code: "E_AUTH_INVALID" } });
  return false;
}

async function serve(req, res) {
  const url = new URL(req.url, "http://x");
  const reported = /^\/v1\/moderation\/reports\/([0-9a-f]{64})$/.exec(url.pathname)?.[1];
  if (reported !== undefined && req.method === "DELETE") {
    if (!allowed(req, res, "dismiss_reports", reported)) return undefined;
    queue.delete(reported);
    return res.writeHead(204).end();
  }
  if (url.pathname === "/v1/moderation/reports") {
    if (!allowed(req, res, "read_reports")) return undefined;
    return json(res, 200, { items: [...queue.values()], waiting: queue.size + gateway.more });
  }
  if (url.pathname === "/v1/moderation/actions") {
    if (!allowed(req, res, "read_moderation")) return undefined;
    const from = Number(url.searchParams.get("cursor") ?? 0);
    const all = [...gateway.actions.values()].reverse();
    const next = from + 2 < all.length ? { next: String(from + 2) } : {};
    return json(res, 200, { actions: all.slice(from, from + 2), ...next });
  }
  if (url.pathname.startsWith("/v1/media/")) {
    return res.writeHead(200, { "content-type": photo.type }).end(Buffer.from(photo.bytes));
  }
  if (url.pathname === "/v1/events") {
    const chunks = [];
    for await (const chunk of req) chunks.push(chunk);
    const text = verifyEnvelope(Buffer.concat(chunks).toString());
    const event = parse(text);
    if (event.kind === "device.grant" && !gateway.operators.has(event.account)) {
      return json(res, 403, { error: { code: "E_ATTESTATION_MISSING" } });
    }
    gateway.received.push(event);
    if (event.kind === "mod.action") {
      const { target, action } = event.content;
      if (gateway.gone) return json(res, 400, { error: { code: "E_TARGET_UNKNOWN" } });
      const post = action === "hide" ? { post: queue.get(target).post } : {};
      if (action === "restore") gateway.actions.delete(target);
      else if (action !== "remove") gateway.actions.set(target, { action: text, ...post });
      queue.delete(target);
    }
    return json(res, 201, { id: event.id });
  }
  return json(res, 404, { error: { code: "E_NOT_FOUND" } });
}

const server = await createServer({
  root: fileURLToPath(new URL("./moderation", import.meta.url)),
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
    traffic.push(`${url}\n${request.postData() ?? ""}`);
  });
  const press = (name) => page.getByRole("button", { name, exact: true }).click();
  const screen = async (title) => {
    await page.getByRole("heading", { level: 1, name: title, exact: true }).waitFor();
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
      const name = `moderation-${String(shot).padStart(2, "0")}.png`;
      await page.screenshot({ path: join(shots, name), fullPage: true });
    }
  };
  const done = async (said) => {
    const status = page.getByText(said, { exact: true });
    await status.waitFor();
    assert.ok(await status.evaluate((p) => p === document.activeElement), "se perdió el foco");
  };
  const actions = () => gateway.received.filter((e) => e.kind === "mod.action");

  // La cuenta de moderación, aparte de la personal.
  await page.goto(origin);
  await screen("Moderar Social");
  await press("Crear la cuenta de moderación");
  await page.getByRole("heading", { name: "Copia tus 24 palabras" }).waitFor();
  const words = await page
    .getByRole("list", { name: "Tus 24 palabras" })
    .getByRole("listitem")
    .evaluateAll((items) => items.map((item) => item.lastElementChild.textContent));
  assert.equal(words.length, 24);
  await press("Ya las copié");
  for (const label of await page.getByLabel(/^Palabra \d+$/).all()) {
    const name = await label.getAttribute("name");
    await label.fill(words[Number(name.replace("word-", ""))]);
  }
  await press("Continuar");
  await page.getByText("Tendrás que escribir las 24 palabras en cada decisión.").waitFor();
  await screen("Protege tu cuenta en este equipo");
  await press("Seguir sin eso");

  // El servidor todavía no la conoce.
  await page.getByText("Este servidor todavía no reconoce esta cuenta").waitFor();
  await screen("Moderación");
  const code = await page.locator("main p.font-mono").innerText();
  assert.match(code, /^[0-9a-f]{64}$/);
  const databases = await page.evaluate(async () =>
    (await indexedDB.databases()).map(({ name }) => name),
  );
  assert.deepEqual(databases, ["social-moderation"], "no toca las llaves de la cuenta personal");
  gateway.operators.add(code);
  await press("Reintentar");
  console.log("✔ crear la cuenta de moderación y darse a conocer");

  const list = page.getByRole("list", { name: "Reportes", exact: true });
  const item = (text) => list.locator(":scope > li").filter({ hasText: text });
  const first = item("3 personas reportaron esta publicación");
  await first.waitFor();
  assert.equal(await list.locator(":scope > li").count(), 3);
  assert.match(await first.innerText(), /Es una estafa · 2\s+Publicidad o mensajes repetidos · 1/);
  await first.getByText("Lo que contaron (2)").click();
  await first.getByText("<b>Ojo</b>").waitFor();
  await first.getByRole("img").waitFor();
  await item("1 persona reportó esta cuenta").getByText("Tu banco amigo").waitFor();
  await screen("Moderación");
  console.log("✔ leer los reportes");

  // Ocultar. Cada decisión pide las palabras: unas equivocadas no firman nada.
  await first.getByRole("button", { name: "Decidir" }).click();
  const confirm = page.getByRole("button", { name: "Confirmar" });
  assert.ok(await confirm.isDisabled());
  await page.getByLabel("Ocultar la publicación").check();
  const why = page.getByLabel("¿Por qué?");
  assert.equal(await why.inputValue(), "scam", "el motivo más reportado");
  await screen("Moderación");
  const phrase = page.getByLabel("Las 24 palabras de la cuenta de moderación");
  const other = await createKeyring({ store: { load: async () => undefined } }).create();
  await phrase.fill(other.phrase("es"));
  await confirm.click();
  await page.getByRole("alert").filter({ hasText: /\S/ }).waitFor();
  assert.equal(await phrase.inputValue(), "", "las palabras se quedaron en la página");
  assert.equal(actions().length, 0);
  const signed = async (choice) => {
    await page.getByLabel(choice).check();
    await phrase.fill(words.join(" "));
    await confirm.click();
  };
  await signed("Ocultar la publicación");
  await done("Listo: Ocultar la publicación.");
  await first.waitFor({ state: "detached" });
  const hide = actions().at(-1);
  assert.deepEqual(hide.content, { action: "hide", reason_code: "scam", target: parse(scam).id });
  assert.equal(hide.signer, code, "la firma la llave principal");
  console.log("✔ ocultar, con las palabras correctas");

  // Lo de una cuenta: su foto, su perfil y suspenderla.
  const account = item("1 persona reportó esta cuenta");
  await account.getByRole("button", { name: "Decidir" }).click();
  await signed("Retirar el perfil");
  await done("Listo: Retirar el perfil.");
  assert.equal(actions().at(-1).content.target, parse(fake).id);
  // Algo que ya no está: se dice, y el formulario sigue abierto.
  await account.getByRole("button", { name: "Decidir" }).click();
  gateway.gone = true;
  await signed("Retirar el perfil");
  await page.getByRole("alert").filter({ hasText: /\S/ }).waitFor();
  gateway.gone = false;
  await why.selectOption("other");
  await signed("Suspender la cuenta");
  await done("Listo: Suspender la cuenta.");
  assert.deepEqual(actions().at(-1).content, {
    action: "suspend",
    reason_code: "other",
    target: evaId,
  });

  // Descartar no publica nada.
  const insult = item("Insulto inventado");
  const before = gateway.received.length;
  await insult.getByRole("button", { name: "Decidir" }).click();
  await page.getByLabel("Descartar los reportes").check();
  assert.equal(await why.count(), 0);
  await phrase.fill(words.join(" "));
  await confirm.click();
  await done("Listo: Descartar los reportes.");
  await page.getByText("No hay reportes por revisar.").waitFor();
  assert.equal(gateway.received.length, before);
  assert.equal(queue.size, 0);
  console.log("✔ retirar, suspender y descartar");

  // Bloquear una foto, por su huella. Hay más cosas esperando de las que caben.
  const again = await say(eva, "Otra vez", { media: [photo.cid, photo.cid] });
  queue.set(parse(again).id, {
    target: parse(again).id,
    post: again,
    people: 1,
    reasons: { code_from_the_future: 1 },
    notes: [],
    since: start,
  });
  gateway.more = 7;
  await press("Actualizar");
  await page.getByText("Hay 7 más. Saldrán cuando atiendas estas.").waitFor();
  await press("Decidir");
  assert.equal(await why.count(), 0);
  await signed("Bloquear su foto");
  await done("Listo: Bloquear su foto.");
  assert.equal(actions().at(-1).content.target, photo.digest);
  console.log("✔ bloquear una foto");

  // Deshacer.
  await press("En vigor");
  const inForce = page.getByRole("list", { name: "En vigor" }).locator(":scope > li");
  await inForce.filter({ hasText: "Foto bloqueada" }).waitFor();
  await inForce.filter({ hasText: /suspendida hasta el/ }).waitFor();
  assert.equal(await inForce.count(), 2);
  await press("Ver más");
  const hidden = inForce.filter({ hasText: "Publicación oculta" });
  await hidden.getByText("Mándame plata").waitFor();
  await hidden.getByText("Tiene fotos. No se muestran mientras esté oculta.").waitFor();
  await hidden.getByRole("button", { name: "Deshacer" }).click();
  await screen("Moderación");
  await phrase.fill(words.join(" "));
  await press("Firmar y deshacer");
  await done("Listo: se deshizo.");
  await page.waitForFunction(() => document.querySelectorAll("main ul > li").length === 2);
  const undo = actions().at(-1);
  assert.deepEqual(undo.content, {
    action: "restore",
    reason_code: "scam",
    target: parse(scam).id,
  });
  assert.ok(undo.created_at > hide.created_at, "deshacer va después");
  console.log("✔ ver lo que está en vigor y deshacerlo");

  // El permiso del navegador se renueva desde aquí.
  await page.goto(`${origin}/?days=85`);
  await page.getByText("El permiso de este navegador vence el").waitFor();
  await screen("Moderación");
  await phrase.fill(words.join(" "));
  await press("Renovar el permiso");
  await page.getByText("El permiso de este navegador vence el").waitFor({ state: "detached" });
  const grant = gateway.received.filter((e) => e.kind === "device.grant").at(-1);
  assert.ok(grant.content.expires_at > start + 170 * 86_400);
  console.log("✔ renovar el permiso del navegador");

  for (const sent of traffic) assert.ok(!sent.includes(words.slice(0, 3).join(" ")));
  assert.deepEqual(foreign, [], "la página pide algo a otro servidor (I-6)");
  assert.deepEqual(errors, []);
  console.log("✔ las palabras no salen del equipo, y nada de terceros");
} finally {
  await browser.close();
  await server.close();
}
