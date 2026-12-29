#!/usr/bin/env node
// La zona de la persona en un navegador de verdad (Chromium), con una ubicación simulada.
// Es la prueba 2 de `docs/07` §8: en toda la sesión no sale ninguna coordenada (I-2).

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

import { openApp } from "./list-app.mjs";

const readPack = (name) => readFile(new URL(`../../../data/zones/${name}`, import.meta.url));
const { catalog } = JSON.parse(
  await readFile(new URL("../../../data/zones/manifest.json", import.meta.url), "utf8"),
);
// La ciudad del catálogo cae en dos regiones: el norte y el sur.
const [north, south] = ["8366e4fffffffff.bin", "8366e0fffffffff.bin"];
const pack = await readPack(north);
const [PATH, SOUTH] = [north, south].map((name) => `/v1/zones/packs/${catalog}/${name}`);

/** Un número con tres decimales o más, como el de una latitud o una longitud. */
const COORDINATE = /\d{1,3}[.,]\d{3,}/;
/** Las cifras en que acaban todos los puntos de esta prueba, con el formato que sea. */
const DIGITS = /12345/;
/** Una celda H3 más fina que la región del paquete, que es de resolución 3. */
const CELL = /\b8[4-9a-f][0-9a-f]{13}\b/;
assert.match('{"lat":4.6512}', COORDINATE);
assert.match("8966e42c18bffff", CELL);

// Puntos inventados: tres en la ciudad del catálogo y uno en medio del Atlántico.
const here = { latitude: 4.7012345, longitude: -74.0912345 };
const far = { latitude: 4.7512345, longitude: -74.0412345 };
const southwest = { latitude: 4.6012345, longitude: -74.1512345 };
const ocean = { latitude: 10.1012345, longitude: -29.9012345 };

const { tab, node, requests, close } = await openApp();
const context = tab.context();

/** Todo lo que el navegador manda: dirección, cabeceras y cuerpo. También por WebSocket. */
const traffic = [];
context.on("request", (request) => {
  traffic.push(
    request
      .allHeaders()
      .catch(() => request.headers())
      .then((headers) =>
        [request.method(), request.url(), JSON.stringify(headers), request.postData()].join("\n"),
      ),
  );
});
tab.on("websocket", (socket) => {
  traffic.push(Promise.resolve(socket.url()));
  socket.on("framesent", ({ payload }) => traffic.push(Promise.resolve(String(payload))));
});
const printed = [];
tab.on("console", (message) => printed.push(message.text()));

/** Busca la zona. Devuelve lo encontrado o el código de fallo. */
const find = (options = {}, crowded = []) =>
  tab.evaluate(
    async ({ options, crowded }) => {
      try {
        window.finder ??= {};
        const key = crowded.join();
        window.finder[key] ??= window.zones(crowded);
        return await window.finder[key].find(options);
      } catch (e) {
        return e.code ?? String(e);
      }
    },
    { options, crowded },
  );
const packs = () => requests.filter((r) => r.path.startsWith("/v1/zones/")).map((r) => r.path);

try {
  // La página se vuelve a abrir para escuchar también lo que pide al cargar.
  await tab.reload();
  await tab.waitForFunction(() => window.zones !== undefined);

  await context.setGeolocation(here);
  assert.equal(await find(), "E_ZONES_LOCATION_DENIED");
  assert.deepEqual(packs(), []);
  console.log("✔ sin permiso no se pide nada");

  await context.grantPermissions(["geolocation"]);
  assert.equal(await find(), "E_NOT_FOUND");
  const changed = Buffer.from(pack);
  changed[changed.length - 3] ^= 1;
  node.packs.set(PATH, changed);
  assert.equal(await find(), "E_ZONES_FILE");
  node.packs.set(PATH, pack);
  const alone = await find();
  assert.deepEqual([alone.chosen.level, alone.public.level], [4, 0]);
  console.log("✔ un mapa cambiado se rechaza, y sin gente solo queda la zona global");

  // La misma persona, en su barrio, cuando solo la localidad tiene gente suficiente.
  const locality = alone.chosen;
  const barrio = await find({ precision: 5 }, [locality.id]);
  assert.equal(barrio.chosen.level, 5);
  assert.equal(barrio.chosen.parent, locality.id);
  assert.deepEqual(barrio.public, locality);
  const before = packs().length;
  await context.setGeolocation(far);
  const moved = await find({ current: locality.id }, [locality.id]);
  assert.equal(moved.chosen.level, 4);
  assert.notEqual(moved.chosen.id, locality.id);
  assert.equal(packs().length, before);
  console.log("✔ barrio, localidad y mudanza, con una sola descarga");

  node.packs.set(SOUTH, await readPack(south));
  await context.setGeolocation(southwest);
  const other = await find({ current: moved.chosen.id }, [locality.id]);
  assert.notEqual(other.chosen.id, moved.chosen.id);
  assert.deepEqual(packs().slice(before), [SOUTH]);
  console.log("✔ al pasar a otra región se descarga su mapa");

  await context.setGeolocation(ocean);
  const sea = await find({ precision: 5 }, [locality.id]);
  assert.deepEqual([sea.chosen.source, sea.public.level], ["h3", 0]);
  assert.equal(packs().length, before + 1);
  console.log("✔ donde no hay mapa no se pide nada");

  assert.deepEqual(new Set(packs()), new Set([PATH, SOUTH]));
  const sent = await Promise.all(traffic);
  // Se escuchó de verdad: están la página, el núcleo y el paquete.
  for (const part of ["/app/src/zones.ts", "social_core_bg.wasm", PATH]) {
    assert.ok(
      sent.some((text) => text.includes(part)),
      part,
    );
  }
  const kept = await tab.evaluate(async () =>
    JSON.stringify([
      { ...localStorage },
      { ...sessionStorage },
      document.cookie,
      (await indexedDB.databases()).map((d) => d.name),
      location.href,
    ]),
  );
  const results = JSON.stringify([alone, barrio, moved, other, sea]);
  // La versión del navegador, que manda él solo, se parece a una coordenada.
  const agent = await tab.evaluate(() => navigator.userAgent);
  for (const text of [...sent, ...printed, kept, results]) {
    for (const secret of [COORDINATE, DIGITS, CELL]) {
      assert.doesNotMatch(text.replaceAll(agent, ""), secret);
    }
  }
  console.log(`✔ ninguna coordenada en ${sent.length} peticiones, la consola ni lo guardado`);
} finally {
  await close();
}
