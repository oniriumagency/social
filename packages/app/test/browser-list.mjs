#!/usr/bin/env node
// El alta y la renovación en un navegador de verdad (Chromium), con pruebas anónimas de
// verdad. El nodo es de mentira: sirve el corte y las confirmaciones de los vectores dorados.
// Contra un nodo real lo prueba `services/registry/tests/entrance.rs`.

import assert from "node:assert/strict";

import { answer, membershipVectors, openApp, refuse } from "./list-app.mjs";

const { text, vectors } = await membershipVectors();
const vector = (name) => vectors.valid.find((v) => v.name === name);
const { tab, node, requests, sent, close } = await openApp();

const WASM = "/core/src/generated/social_membership_bg.wasm";
const downloaded = () => requests.some((r) => r.path === WASM);

try {
  const { witnesses, phrase } = vectors;
  /** Un alta o renovación completa. Devuelve el código de fallo o el estado. */
  const join = (now, options = {}) =>
    tab.evaluate(
      async ({ now, witnesses, options }) => {
        const membership = window.membership(now, witnesses);
        try {
          const ready = await membership.prepare();
          if (ready.state === "listed") return { ...ready.status, resumed: true };
          return await ready.finish({ label: "Prueba", ...options });
        } catch (e) {
          return e.code ?? String(e);
        }
      },
      { now, witnesses, options },
    );

  assert.equal(await join(vectors.valid[0].now), "E_KEYS_MISSING");
  const account = await tab.evaluate(async (phrase) => {
    const pending = await window.keyring.restore(phrase);
    return (await pending.finish({ label: "Prueba", passkey: true })).account;
  }, phrase);
  // Tener cuenta y publicar no descarga el sistema de pruebas.
  assert.equal(downloaded(), false);
  console.log("✔ el módulo de alta no se descarga antes de tiempo");

  const first = vector("alta con nivel 2");
  assert.equal(await join(first.now), "E_LIST_EMPTY");
  const invalid = (name) => vectors.invalid.find((v) => v.name === name).cut;
  // Un nodo que inventa un corte para descubrir a la persona no recibe nada.
  node.cuts = { level2: invalid("un corte sin la firma de los testigos") };
  assert.equal(await join(first.now), "E_WITNESS_QUORUM");
  node.cuts = { level2: invalid("un corte firmado por quien no es testigo") };
  assert.equal(await join(first.now), "E_WITNESS_QUORUM");
  node.cuts = { level2: invalid("un corte sin la persona") };
  assert.equal(await join(first.now), "E_CRYPTO_NOT_A_MEMBER");
  assert.deepEqual(sent(), []);
  node.cuts = { level2: invalid("un corte de más de 24 horas") };
  assert.equal(await join(first.now), "E_CUT_STALE");
  node.cuts = { level2: vector("alta con nivel 1").cut };
  assert.equal(await join(first.now), "E_CUT_GROUP");
  assert.deepEqual(sent(), []);
  console.log("✔ un corte falso no saca nada del navegador");

  // Se corta la respuesta. La entrada queda guardada y se repite igual, sin pedir la huella.
  const confirm = (v) => (res, body) => {
    const entry = JSON.parse(body);
    assert.equal(entry.id, v.confirmed.id);
    assert.equal(entry.body.account, account);
    assert.ok(entry.proof.length > 1000);
    answer(res, JSON.stringify(v.confirmed));
  };
  // Y un grupo que ya tuvo cortes no puede quedarse sin ellos.
  node.cuts = { level1: vector("alta con nivel 1").cut };
  assert.equal(await join(first.now), "E_NOT_FOUND");
  node.cuts = { level2: first.cut };
  node.deliver = (res) => res.destroy();
  assert.equal(await join(first.now), "E_NETWORK");
  // Un nodo que contesta con otra cosa no engaña a la app.
  node.deliver = answer;
  assert.equal(await join(first.now), "E_RESPONSE_INVALID");
  node.deliver = confirm(first);
  const listed = await join(first.now + 60);
  const { valid_from, valid_until, level_until } = first.confirmed.body;
  assert.deepEqual(listed, {
    level: 2,
    validFrom: valid_from,
    validUntil: valid_until,
    levelUntil: level_until,
    renewAt: valid_from + 5 * 86_400,
    resumed: true,
  });
  // Chromium puede repetir por su cuenta una petición cortada: todas llevan lo mismo.
  assert.ok(sent().length >= 3);
  assert.equal(new Set(sent()).size, 1);
  console.log("✔ alta con huella, también si se corta la conexión");

  // En los 30 días finales se renueva con el código de la época siguiente: la app recuerda
  // que ya tiene el de la actual.
  const renewal = vector("renovación en los 30 días finales");
  // El nodo tiene cortes nuevos: uno de otra fecha no serviría.
  assert.equal(await join(renewal.now), "E_CUT_STALE");
  node.cuts = { level2: renewal.cut };
  node.deliver = confirm(renewal);
  assert.equal((await join(renewal.now)).validUntil, renewal.confirmed.body.valid_until);
  const kept = await tab.evaluate(async () => (await window.keyring.status()).grantExpiresAt);
  assert.equal(kept, renewal.now + 90 * 86_400);
  console.log("✔ renovar");

  // La rechazan: no se repite la misma, se hace otra. Y la frase sirve sin huella.
  node.deliver = refuse(400, "E_RENEWAL_ORDER");
  assert.equal(await join(renewal.now), "E_RENEWAL_ORDER");
  const wrong = vectors.phrase.split(" ").reverse().join(" ");
  assert.match(await join(renewal.now, { phrase: wrong }), /^E_CRYPTO_PHRASE_/);
  node.deliver = confirm(renewal);
  const again = await join(renewal.now, { phrase });
  assert.deepEqual([again.level, again.resumed], [2, undefined]);
  // Si solo está en el grupo de nivel 1, entra con ese nivel.
  const low = vector("alta con nivel 1");
  node.cuts = { level2: invalid("un corte sin la persona"), level1: low.cut };
  await tab.evaluate(() => window.keyring.forget());
  await tab.evaluate(async (phrase) => {
    const pending = await window.keyring.restore(phrase);
    await pending.finish({ label: "Prueba", passkey: false });
  }, phrase);
  assert.equal(await join(low.now), "E_KEYS_PHRASE_NEEDED");
  node.deliver = confirm(low);
  const basic = await join(low.now, { phrase });
  assert.deepEqual([basic.level, basic.levelUntil], [1, undefined]);
  assert.equal(basic.renewAt, basic.validFrom + 10 * 86_400);
  console.log("✔ con la frase, y con nivel 1");

  const report = await tab.evaluate(
    async (text) => (await window.loadMembership()).runVectorSuite(text),
    text,
  );
  assert.deepEqual(report, { passed: 23, failures: [] });
  console.log("✔ vectores del alta en el navegador");
} finally {
  await close();
}
