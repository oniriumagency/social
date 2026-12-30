#!/usr/bin/env node
// El recorrido completo de la bienvenida en un navegador de verdad (Chromium), con pruebas
// anónimas de verdad y un nodo de mentira. En cada pantalla: accesibilidad (axe, WCAG AA) y
// ancho de teléfono pequeño. Con SOCIAL_APP_SHOTS=<carpeta> guarda una captura de cada una.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import tailwindcss from "@tailwindcss/vite";
import { chromium } from "playwright";
import { createServer } from "vite";

import { es } from "../../i18n/src/es.ts";
import { answer, fakeNode, membershipVectors, virtualPasskey } from "./list-app.mjs";

const root = fileURLToPath(new URL("../../../", import.meta.url));
const args = ["run", "--quiet", "--locked", "-p", "xtask", "--", "guest"];
const guest = JSON.parse(execFileSync("cargo", args, { cwd: root, maxBuffer: 4 * 1024 * 1024 }));
const { vectors } = await membershipVectors();
const wait = vectors.wait.find((v) => v.name === "cuatro inscripciones nuevas");
// El alta es de meses después, cuando ya no hay que esperar a nadie: así vale su corte.
const listed = vectors.valid.find((v) => v.name === "alta en los 30 días finales");
const zones = new URL("../../../data/zones/", import.meta.url);
const { catalog, files } = JSON.parse(await readFile(new URL("manifest.json", zones), "utf8"));

const texts = Object.values(es).join("\n");
const AXE = createRequire(import.meta.url).resolve("axe-core/axe.min.js");
const shots = process.env["SOCIAL_APP_SHOTS"];

const { node, requests, handle } = fakeNode();
for (const { name } of files) {
  const path = `/v1/zones/packs/${catalog}/${name}`;
  node.packs.set(path, await readFile(new URL(name, zones)));
}
node.boxes.set(guest.box, Buffer.from(guest.parcel, "hex"));

const server = await createServer({
  root: fileURLToPath(new URL("./welcome", import.meta.url)),
  configFile: false,
  logLevel: "error",
  plugins: [
    tailwindcss(),
    {
      name: "nodo-de-mentira",
      configureServer: ({ middlewares }) => {
        middlewares.use((req, res, next) => {
          if (req.url?.startsWith("/v1/")) void handle(req, res);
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

/** Un navegador nuevo. */
async function open(options = {}) {
  const context = await browser.newContext({
    viewport: { width: 320, height: 700 },
    locale: "es",
    ...options,
  });
  const page = await context.newPage();
  page.setDefaultTimeout(20_000);
  page.on("pageerror", (error) => errors.push(String(error)));
  page.on("console", (message) => {
    // Un 404 del nodo sale en la consola aunque la app lo espere.
    const expected = message.text().startsWith("Failed to load resource");
    if (message.type() === "error" && !expected) errors.push(message.text());
  });
  page.on("request", (request) => {
    const url = request.url();
    if (!url.startsWith(origin) && !url.startsWith("data:")) foreign.push(url);
    traffic.push(`${url}\n${request.postData() ?? ""}`);
  });
  await virtualPasskey(context, page);
  const at = (now) =>
    page.goto(
      `${origin}/?${new URLSearchParams({ now, witness: vectors.witnesses[0], root: guest.invite_root_key })}`,
    );
  /** Espera una pantalla y la revisa. Al llegar, el foco está en el título. */
  const screen = async (title, { photo = true, arriving = true } = {}) => {
    const heading = page.getByRole("heading", { level: 1, name: title });
    await heading.waitFor();
    if (arriving) {
      const focused = await heading.evaluate((h) => h === document.activeElement);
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
    if (shots && photo) {
      shot += 1;
      const name = `${String(shot).padStart(2, "0")}.png`;
      await page.screenshot({ path: join(shots, name), fullPage: true });
    }
  };
  const press = (name) => page.getByRole("button", { name, exact: true }).click();
  const alert = (text) => page.getByRole("alert").filter({ hasText: text }).waitFor();
  return { context, page, at, screen, press, alert };
}

try {
  // Una cuenta nueva: las palabras se enseñan, se comprueban y no se quedan en la página.
  {
    const { context, page, at, screen, press, alert } = await open();
    await at(guest.now);
    await screen("Habla con la gente de tu zona");
    await page.getByLabel("Código de invitación").fill("corto");
    await press("Crear mi cuenta");
    await alert("Ese código no está bien escrito");
    await page.getByLabel("Código de invitación").fill(guest.code);
    await press("Crear mi cuenta");
    // Sin captura: aunque sean de prueba, unas palabras no van a ninguna imagen.
    await screen("Copia tus 24 palabras", { photo: false });
    const words = await page
      .getByRole("list", { name: "Tus 24 palabras" })
      .getByRole("listitem")
      .evaluateAll((items) => items.map((item) => item.lastElementChild.textContent));
    assert.equal(words.length, 24);
    assert.ok(words.every((word) => /^\p{L}+$/u.test(word)));

    const answers = async (fix) => {
      for (const label of await page.locator("form label").allTextContents()) {
        const place = Number(label.match(/\d+/)[0]) - 1;
        await page.getByLabel(label, { exact: true }).fill(fix(words[place]));
      }
      await press("Continuar");
    };
    await press("Ya las copié");
    await screen("Comprueba tu copia");
    assert.equal(await page.getByRole("textbox").count(), 4);
    await answers(() => "nada");
    await alert("Alguna no coincide");
    // Con mayúsculas también valen: es lo que pone el teclado de muchos teléfonos.
    await answers((word) => word.toUpperCase());
    await screen("Protege tu cuenta en este equipo");
    const left = await page.evaluate(() => document.body.innerText + JSON.stringify(localStorage));
    // Alguna palabra puede salir también en los textos de la app, como «escribir».
    const secret = words.filter((word) => word.length > 6 && !texts.includes(word));
    assert.ok(secret.length > 0);
    assert.deepEqual(
      secret.filter((word) => left.includes(word)),
      [],
    );
    await press("Usar huella, rostro o PIN");
    await screen("Usa tu invitación");
    // El código del principio sigue ahí.
    await press("Comprobar el código");
    await page.getByText("Tu invitación sirve hasta el").waitFor();
    await page.reload();
    await screen("Usa tu invitación", { photo: false });
    assert.equal(await page.getByLabel("Código de invitación").inputValue(), "");
    assert.ok(!traffic.some((text) => words.some((w) => w.length > 6 && text.includes(w))));
    await context.close();
    console.log("✔ cuenta nueva, con las palabras comprobadas y la huella");
  }

  // La persona de los vectores, de principio a fin y volviendo a abrir la página.
  const { context, page, at, screen, press, alert } = await open();
  await at(guest.now);
  await press("Ya tengo mis 24 palabras");
  await screen("Entra con tus 24 palabras");
  const words = page.getByLabel("Tus 24 palabras");
  assert.equal(await words.getAttribute("spellcheck"), "false");
  await words.fill("una frase que no es");
  await press("Continuar");
  await alert("Las palabras no están bien");
  assert.equal(await words.inputValue(), "");
  await words.fill(vectors.phrase);
  await press("Continuar");
  await screen("Protege tu cuenta en este equipo", { photo: false });
  await press("Usar huella, rostro o PIN");

  const code = page.getByLabel("Código de invitación");
  await code.fill(guest.code.replace(/.$/, (last) => (last === "0" ? "1" : "0")));
  await press("Comprobar el código");
  await alert("Ese código no está bien escrito");
  await code.fill(guest.code);
  node.boxes.delete(guest.box);
  await press("Comprobar el código");
  await alert("No encontramos esa invitación");
  node.boxes.set(guest.box, Buffer.from(guest.parcel, "hex"));
  await press("Comprobar el código");
  await page.getByText("Tu invitación sirve hasta el").waitFor();
  node.cuts = { level2: wait.before };
  await screen("Usa tu invitación", { arriving: false });
  node.deliver = (res) => res.destroy();
  await press("Entrar con esta invitación");
  await alert("No hay conexión con Social");
  node.deliver = (res) => answer(res, JSON.stringify(guest.confirmed));
  await page.reload();
  console.log("✔ invitación, con sus avisos y un corte de red");

  await screen("¿Desde dónde hablas?");
  await press("Sugerir con mi ubicación");
  await alert("No diste permiso");
  const search = page.getByLabel("Buscar por nombre");
  await search.fill("no existe tal sitio");
  await page.getByText("No hay ninguna zona con ese nombre").waitFor();
  await search.fill("usaquen");
  await page.getByRole("button", { name: /^Usaquén Localidad, Bogotá$/ }).click();
  await page.getByText("Elegiste Usaquén").waitFor();
  await context.grantPermissions(["geolocation"]);
  await context.setGeolocation({ latitude: 10.1012345, longitude: -29.9012345 });
  await press("Sugerir con mi ubicación");
  await page.getByText("Todavía no tenemos el mapa").waitFor();
  await context.setGeolocation({ latitude: 4.7012345, longitude: -74.0912345 });
  await press("Sugerir con mi ubicación");
  await page.getByText("Elegiste Engativá").waitFor();
  await screen("¿Desde dónde hablas?", { arriving: false });
  for (const source of ["OpenStreetMap", "Catastro Distrital"]) {
    await page.getByRole("link", { name: source }).waitFor();
  }
  assert.ok(await page.getByText("ODbL-1.0").first().isVisible());
  await press("Usar Engativá");
  console.log("✔ zona a mano y sugerida, con las fuentes del mapa a la vista");

  node.cuts = { level2: wait.cut };
  await at(wait.now);
  await screen("Falta esperar un poco");
  // Un corte viejo suele ser el reloj del equipo.
  await at(wait.now + 3 * 86_400);
  await alert("Revisa que la fecha y la hora");
  node.cuts = { level2: listed.cut };
  await at(listed.now);
  await page.getByText("la página puede dejar de responder").waitFor();
  await screen("Termina tu cuenta");
  node.deliver = (res, body) => {
    assert.equal(JSON.parse(body).id, listed.confirmed.id);
    answer(res, JSON.stringify(listed.confirmed));
  };
  await press("Terminar");
  await screen("Tu cuenta está creada");
  await page.getByText("Hablas desde Engativá").waitFor();
  await page.reload();
  await screen("Tu cuenta está creada", { photo: false });
  await at(listed.confirmed.body.valid_from + 6 * 86_400);
  await page.getByRole("heading", { name: "Renueva tu cuenta" }).waitFor();
  console.log("✔ espera, reloj cambiado, alta y renovación");

  for (const text of [...traffic, ...requests.map((r) => JSON.stringify(r))]) {
    // Sin las llaves, firmas y pruebas en hexadecimal: en los 400.000 caracteres de una prueba
    // anónima, siete cifras seguidas salen por azar una vez de cada 170.
    const plain = text.replace(/[0-9a-f]{64,}/g, "");
    const leaked = ["1012345", "9012345", "7012345", "0912345"].some((d) => plain.includes(d));
    assert.ok(!leaked, "salió una coordenada");
    assert.ok(!text.includes(vectors.phrase.split(" ").slice(0, 3).join(" ")), "salió la frase");
  }
  assert.deepEqual(foreign, [], "la página pide algo a otro servidor (I-6)");
  assert.deepEqual(errors, []);
  console.log("✔ ni palabras ni ubicación fuera del equipo, y nada de terceros");
} finally {
  await browser.close();
  await server.close();
}
