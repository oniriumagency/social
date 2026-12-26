#!/usr/bin/env node
// Las llaves en un navegador de verdad (Chromium) con una passkey simulada por el propio
// navegador: crear la cuenta, firmar, renovar con huella, y lo que pasa cuando algo falta.
// Sirve los archivos del repositorio en local, sin nada de terceros (I-6).

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { stripTypeScriptTypes } from "node:module";
import { fileURLToPath } from "node:url";

import { chromium } from "playwright";

const packages = fileURLToPath(new URL("../../", import.meta.url));
const FILE = /^\/(app|core)\/src\/(generated\/)?[a-z_]+\.(ts|js|wasm)$/;
const page = `<!doctype html><meta charset="utf-8"><title>llaves</title>
<script type="importmap">{"imports":{"@social/core":"/core/src/index.ts"}}</script>
<script type="module">
  import * as core from "@social/core";
  import { createKeyring } from "/app/src/keyring.ts";
  await core.initCore();
  window.core = core;
  window.keyring = createKeyring();
  // Código estable de lo que falla, o "bien".
  window.code = (promise) => promise.then(() => "bien", (e) => e.code ?? String(e));
</script>`;

const server = createServer(async (req, res) => {
  const path = req.url ?? "/";
  if (path === "/") {
    res.writeHead(200, { "content-type": "text/html; charset=utf-8" }).end(page);
    return;
  }
  if (!FILE.test(path)) {
    res.writeHead(404).end();
    return;
  }
  const body = await readFile(packages + path.slice(1));
  if (path.endsWith(".wasm")) {
    res.writeHead(200, { "content-type": "application/wasm" }).end(body);
    return;
  }
  const code = path.endsWith(".ts") ? stripTypeScriptTypes(body.toString()) : body;
  res.writeHead(200, { "content-type": "text/javascript; charset=utf-8" }).end(code);
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
// Las passkeys necesitan un nombre, no una IP.
const url = `http://localhost:${server.address().port}/`;
const browser = await chromium.launch();

/** Un navegador nuevo, con un autenticador que da un secreto (PRF) o que no. */
async function open(hasPrf) {
  const context = await browser.newContext();
  const tab = await context.newPage();
  tab.setDefaultTimeout(20_000);
  const cdp = await context.newCDPSession(tab);
  await cdp.send("WebAuthn.enable");
  const { authenticatorId } = await cdp.send("WebAuthn.addVirtualAuthenticator", {
    options: {
      protocol: "ctap2",
      ctap2Version: "ctap2_1",
      transport: "internal",
      hasResidentKey: true,
      hasUserVerification: true,
      hasPrf,
      isUserVerified: true,
      automaticPresenceSimulation: true,
    },
  });
  const load = async () => {
    await tab.goto(url);
    await tab.waitForFunction(() => window.keyring !== undefined);
  };
  await load();
  return { tab, cdp, authenticatorId, load };
}

const DRAFT = {
  created_at: 1_800_000_000,
  kind: "post.create",
  tags: [],
  content: { text: "Hola", lang: "es", zone: { id: "z_3k9dq7m2x4pa", mode: "home" } },
};

try {
  const first = await open(true);

  // Crear: no se termina sin demostrar que se copió la frase.
  const created = await first.tab.evaluate(async () => {
    const account = await window.keyring.create();
    const other = await window.keyring.create();
    const options = { label: "Prueba", passkey: true };
    const unconfirmed = await window.code(account.finish(options));
    const phrase = account.phrase("es");
    const wrong = account.confirm(phrase.split(" ").reverse().join(" "));
    const right = account.confirm(phrase.toUpperCase());
    const status = await account.finish(options);
    const again = await window.code(window.keyring.create());
    // Otra pestaña que empezó antes no pisa la cuenta que ya se guardó.
    other.confirm(other.phrase("en"));
    const race = await window.code(other.finish({ label: "Otra", passkey: false }));
    other.discard();
    const kept = (await window.keyring.status()).account === account.account;
    return { unconfirmed, phrase, wrong, right, status, again, race, kept };
  });
  assert.equal(created.unconfirmed, "E_KEYS_PHRASE_UNCONFIRMED");
  assert.equal(created.phrase.split(" ").length, 24);
  assert.deepEqual([created.wrong, created.right], [false, true]);
  assert.equal(created.again, "E_KEYS_EXIST");
  assert.deepEqual([created.race, created.kept], ["E_KEYS_EXIST", true]);
  assert.equal(created.status.unlock, "passkey");
  const grant = JSON.parse(created.status.grant);
  assert.equal(grant.signer, created.status.account);
  assert.equal(grant.content.device, created.status.device);
  assert.notEqual(created.status.device, created.status.account);
  console.log("✔ crear la cuenta");

  // Tras recargar, firma sin pedir nada, aunque la persona no esté.
  await first.load();
  const verified = (isUserVerified) =>
    first.cdp.send("WebAuthn.setUserVerified", {
      authenticatorId: first.authenticatorId,
      isUserVerified,
    });
  await verified(false);
  const signed = await first.tab.evaluate(async (draft) => {
    const event = await window.keyring.sign(draft);
    const bad = await window.code(window.keyring.sign({ ...draft, content: {} }));
    return { event: JSON.parse(window.core.verifyEnvelope(event)), bad };
  }, DRAFT);
  assert.equal(signed.event.account, created.status.account);
  assert.equal(signed.event.signer, created.status.device);
  assert.equal(signed.bad, "E_SCHEMA");
  console.log("✔ firmar sin pedir nada");

  // Lo guardado no deja sacar la llave, y no contiene la frase.
  const stored = await first.tab.evaluate(`(async () => {
    const db = await new Promise((ok) => {
      const r = indexedDB.open("social-keys", 1);
      r.onsuccess = () => ok(r.result);
    });
    const keys = await new Promise((ok) => {
      const r = db.transaction("keys").objectStore("keys").get("current");
      r.onsuccess = () => ok(r.result);
    });
    const exported = await Promise.all(["pkcs8", "jwk"].map((format) =>
      crypto.subtle.exportKey(format, keys.key.privateKey).then(() => true, () => false)));
    return { exported, copy: keys.sealed.copy.length, names: Object.keys(keys).sort() };
  })()`);
  assert.deepEqual(stored.exported, [false, false]);
  // Nonce, 32 bytes cifrados y etiqueta.
  assert.equal(stored.copy, 24 + 32 + 16);
  assert.deepEqual(stored.names, ["account", "device", "grant", "grantExpiresAt", "key", "sealed"]);
  console.log("✔ la llave no se puede copiar");

  // Renovar sí exige huella o PIN.
  const renew = () => first.tab.evaluate(() => window.code(window.keyring.renew("Prueba")));
  await verified(true);
  assert.equal(await renew(), "bien");
  // Este orden importa: tras fallar, el autenticador simulado queda bloqueado.
  await verified(false);
  assert.equal(await renew(), "E_CRYPTO_PASSKEY_DENIED");
  console.log("✔ renovar con huella");

  // Otro navegador, cuyo gestor no da un secreto: la frase basta.
  const second = await open(false);
  const restored = await second.tab.evaluate(async (phrase) => {
    const { keyring, code, core } = window;
    const typo = await code(keyring.restore(phrase.replace(/ \S+$/, " xilofonista")));
    const account = await keyring.restore(phrase);
    const passkey = await code(account.finish({ label: "Prueba", passkey: true }));
    const status = await account.finish({ label: "Prueba", passkey: false });
    const other = core.AccountSecret.generate();
    const renewals = [
      await code(keyring.renew("Prueba")),
      await code(keyring.renew("Prueba", other.phrase("en"))),
      await code(keyring.renew("Prueba", phrase)),
    ];
    other.free();
    await keyring.forget();
    const gone = [await keyring.status(), await code(keyring.renew("Prueba"))];
    return { typo, passkey, status, renewals, gone };
  }, created.phrase);
  assert.equal(restored.typo, "E_CRYPTO_PHRASE_WORD");
  assert.equal(restored.passkey, "E_CRYPTO_PASSKEY_UNSUPPORTED");
  assert.equal(restored.status.account, created.status.account);
  assert.notEqual(restored.status.device, created.status.device);
  assert.equal(restored.status.unlock, "phrase");
  assert.deepEqual(restored.renewals, ["E_KEYS_PHRASE_NEEDED", "E_KEYS_OTHER_ACCOUNT", "bien"]);
  assert.deepEqual(restored.gone, [undefined, "E_KEYS_MISSING"]);
  console.log("✔ volver con las 24 palabras");
} finally {
  await browser.close();
  server.close();
}
