#!/usr/bin/env node
// Invitar, usar un código y esperar a otras inscripciones, en un navegador de verdad
// (Chromium). El nodo es de mentira y las confirmaciones las firma `xtask guest` con el
// testigo de los vectores. Contra un nodo real lo prueba `services/registry/tests/entrance.rs`.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

import { answer, membershipVectors, openApp, refuse } from "./list-app.mjs";

const root = fileURLToPath(new URL("../../../", import.meta.url));
const args = ["run", "--quiet", "--locked", "-p", "xtask", "--", "guest"];
const guest = JSON.parse(execFileSync("cargo", args, { cwd: root, maxBuffer: 4 * 1024 * 1024 }));
const { vectors } = await membershipVectors();
const waits = (name) => vectors.wait.find((v) => v.name === name);

const { tab, node, requests, sent, close } = await openApp();
const keys = { witnesses: vectors.witnesses, inviteRootKey: guest.invite_root_key };

/** Llama a la app con la hora `now` y devuelve el resultado o el código de lo que falla. */
const app = (now, use, options = {}) =>
  tab.evaluate(
    async ({ now, keys, use, options }) => {
      try {
        const invitations = window.invitations(now, keys);
        const membership = window.membership(now, keys.witnesses);
        // `use` es una de las funciones de abajo, nunca un texto de fuera.
        const run = new Function("invitations", "membership", "options", `return (${use})`);
        return await run(invitations, membership, options);
      } catch (e) {
        return e.code ?? String(e);
      }
    },
    { now, keys, use: `(${use.toString()})(invitations, membership, options)`, options },
  );
const invite = async (invitations, _, { share, phrase }) => {
  const draft = await invitations.prepare();
  return { left: draft.left, ...(await draft.finish({ share, phrase })) };
};
const sentInvites = (invitations) => invitations.sent();
const retry = (invitations) => invitations.retry();
const inviter = (invitations) => invitations.inviter();
const forgetInviter = (invitations) => invitations.forgetInviter();
const use = async (invitations, _, { code, stop }) => {
  const opened = await invitations.open(code);
  if (opened.state === "enrolled") return "ya";
  if (!stop) await opened.finish();
  return { from: opened.from, expiresAt: opened.expiresAt };
};
const join = async (_, membership) => {
  const ready = await membership.prepare();
  return { state: ready.state, until: ready.until };
};
const newAccount = (phrase) =>
  tab.evaluate(async (phrase) => {
    await window.keyring.forget();
    const pending = await window.keyring.restore(phrase);
    return (await pending.finish({ label: "Prueba", passkey: true })).account;
  }, phrase);

try {
  const { now } = guest;
  const inviters = vectors.invalid.find((v) => v.name === "el corte de quienes invitan").cut;
  assert.equal(await app(now, invite, { share: true }), "E_KEYS_MISSING");
  const account = await newAccount(vectors.phrase);

  assert.equal(await app(now, invite, { share: true }), "E_LIST_EMPTY");
  node.cuts = { inviters: { ...inviters, confirmation: undefined } };
  assert.equal(await app(now, invite, { share: true }), "E_WITNESS_QUORUM");
  assert.equal(await app(now + 86_400, invite, { share: true }), "E_WITNESS_QUORUM");
  node.cuts = { inviters };
  assert.equal(await app(now + 86_400, invite, { share: true }), "E_CUT_STALE");
  assert.equal(node.boxes.size, 0);

  // Se corta la conexión: la invitación queda guardada y se entrega la misma después.
  node.store = (res) => res.destroy();
  assert.equal(await app(now, invite, { share: true }), "E_NETWORK");
  const [waiting] = await app(now, sentInvites);
  assert.equal(waiting.delivered, false);
  node.store = undefined;
  await app(now, retry);
  assert.deepEqual(await app(now, sentInvites), [{ ...waiting, delivered: true }]);
  assert.equal(node.boxes.size, 1);
  console.log("✔ invitar, también si se corta la conexión");

  // Si el nodo la rechaza, se devuelve la casilla.
  node.store = refuse(400, "E_PARCEL_SIZE");
  assert.equal(await app(now, invite, { share: false }), "E_PARCEL_SIZE");
  node.store = undefined;
  const second = await app(now, invite, { share: false });
  assert.equal(second.left, 9);
  assert.match(second.code, /^([0-9A-Z]{4}-){7}[0-9A-Z]{4}$/);
  const casillas = () =>
    tab.evaluate(async () => {
      const opening = indexedDB.open("social-keys", 1);
      await new Promise((resolve) => (opening.onsuccess = resolve));
      const get = opening.result.transaction("keys").objectStore("keys").get("current");
      await new Promise((resolve) => (get.onsuccess = resolve));
      opening.result.close();
      return get.result.invites.map((i) => i.slot);
    });
  for (let left = 8; left > 0; left -= 1) {
    assert.equal((await app(now, invite, { share: false })).left, left);
  }
  assert.deepEqual((await casillas()).sort(), [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
  assert.equal(await app(now, invite, { share: false }), "E_INVITE_LIMIT");
  // Vencidas, ya no se enseñan.
  assert.deepEqual(await app(now + 8 * 86_400, sentInvites), []);
  console.log("✔ diez casillas distintas y ni una más");

  // El invitado ve quién lo invita solo si quiso decirlo.
  const look = (code) => app(now, use, { code, stop: true });
  assert.equal((await look(waiting.code)).from, account);
  assert.equal((await look(second.code.toLowerCase())).from, undefined);
  assert.equal(await look(`${second.code.slice(0, -1)}!`), "E_INVITE_CODE");

  // Un código de la llave de arranque, en un navegador recién estrenado.
  await newAccount(vectors.phrase);
  assert.equal(await look(guest.code), "E_NOT_FOUND");
  const parcel = Buffer.from(guest.parcel, "hex");
  node.boxes.set(guest.box, Buffer.from(parcel).fill(0, 100, 101));
  assert.equal(await look(guest.code), "E_CRYPTO_AEAD");
  node.boxes.set(guest.box, parcel);
  node.cuts = { level2: waits("cuatro inscripciones nuevas").before };
  node.deliver = refuse(400, "E_CODE_USED");
  assert.equal(await app(now, use, { code: guest.code }), "E_CODE_USED");
  // Se corta la respuesta: se repite la misma, sin otra huella. Y el nodo no engaña a la app.
  node.deliver = (res) => res.destroy();
  assert.equal(await app(now, use, { code: guest.code }), "E_NETWORK");
  node.deliver = answer;
  assert.equal(await app(now, use, { code: guest.code }), "E_RESPONSE_INVALID");
  node.deliver = (res, body) => {
    assert.equal(JSON.parse(body).id, guest.confirmed.id);
    answer(res, JSON.stringify(guest.confirmed));
  };
  // Hasta saber si llegó, no se da de alta la cuenta.
  assert.equal(await app(now, join), "E_ENROLL_PENDING");
  await app(now, retry);
  assert.equal(await app(now, use, { code: guest.code }), "ya");
  // Recuerda quién lo invitó hasta que la persona conteste si quiere seguirle.
  assert.match(await app(now, inviter), /^[0-9a-f]{64}$/);
  await app(now, forgetInviter);
  assert.equal(await app(now, inviter), undefined);
  assert.equal(new Set(sent()).size, 1);
  const before = requests.length;
  assert.equal(await app(now, use, { code: guest.code }), "ya");
  assert.equal(requests.length, before);
  console.log("✔ inscribirse con un código");

  // Con poca gente nueva, espera. Con cinco, o pasado el límite, sigue.
  const four = waits("cuatro inscripciones nuevas");
  node.cuts = { level2: four.cut };
  const later = { state: "waiting", until: four.until };
  assert.deepEqual(await app(four.now, join), later);
  assert.deepEqual(await app(four.until, join), { state: "ready", until: undefined });
  node.cuts = { level2: waits("cinco inscripciones nuevas").cut };
  assert.deepEqual(await app(four.now, join), { state: "ready", until: undefined });
  console.log("✔ esperar a otras inscripciones antes del alta");
} finally {
  await close();
}
