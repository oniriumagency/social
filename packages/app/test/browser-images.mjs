#!/usr/bin/env node
// Preparar y subir una foto en un navegador de verdad (Chromium). La foto lleva un EXIF con un
// lugar inventado: a la persona no se le dice nada y el lugar no sale del dispositivo (I-2, I-7).

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

import { initCore, verifyEnvelope } from "../../core/src/index.ts";
import { checkImage, cleanImage } from "../../core/src/images.ts";
import { openApp } from "./list-app.mjs";

const wasm = new URL("../../core/src/generated/social_core_bg.wasm", import.meta.url);
await initCore(await readFile(wasm));

/** Una entrada de un directorio TIFF. */
function entry(tag, type, count, value) {
  const out = Buffer.alloc(12);
  out.writeUInt16BE(tag, 0);
  out.writeUInt16BE(type, 2);
  out.writeUInt32BE(count, 4);
  value.copy(out, 8);
  return out;
}
const directory = (...entries) =>
  Buffer.concat([Buffer.from([0, entries.length]), ...entries, Buffer.alloc(4)]);
const long = (n) => Buffer.from([0, 0, 0, n]);
const PLACE = Buffer.from("LUGAR-INVENTADO");

/** Mete en un JPEG el giro y un GPS: latitud 1° 2' 3" norte, y el nombre de un lugar. */
function located(jpeg, orientation) {
  // La cabecera ocupa 8, el primer directorio 30 y el del GPS 42.
  const degrees = Buffer.concat([1, 1, 2, 1, 3, 1].map(long));
  const tiff = Buffer.concat([
    Buffer.from("MM\0*\0\0\0\x08", "latin1"),
    directory(entry(0x0112, 3, 1, Buffer.from([0, orientation])), entry(0x8825, 4, 1, long(38))),
    directory(
      entry(1, 2, 2, Buffer.from("N\0")),
      entry(2, 5, 3, long(80)),
      entry(0x1b, 7, PLACE.length, long(104)),
    ),
    degrees,
    PLACE,
  ]);
  const body = Buffer.concat([Buffer.from("Exif\0\0"), tiff]);
  const head = Buffer.from([0xff, 0xe1, 0, 0]);
  head.writeUInt16BE(body.length + 2, 2);
  return Buffer.concat([jpeg.subarray(0, 2), head, body, jpeg.subarray(2)]);
}

const { tab, node, requests, close } = await openApp();

/** Un dibujo hecho en el navegador: la mitad izquierda roja y la derecha azul. */
const drawing = async (width, height, type) =>
  Buffer.from(
    await tab.evaluate(
      async ({ width, height, type }) => {
        const canvas = document.createElement("canvas");
        [canvas.width, canvas.height] = [width, height];
        const context = canvas.getContext("2d");
        context.fillStyle = "#ff0000";
        context.fillRect(0, 0, width, height);
        context.fillStyle = "#0000ff";
        context.fillRect(width / 2, 0, width / 2, height);
        const blob = await new Promise((resolve) => canvas.toBlob(resolve, type));
        return [...new Uint8Array(await blob.arrayBuffer())];
      },
      { width, height, type },
    ),
  );

/** Prepara un archivo y, si se puede, lo sube. Da lo que ve la interfaz, o el código de fallo. */
const send = (file, type) =>
  tab.evaluate(
    async ({ bytes, type }) => {
      try {
        const image = await window.prepareImage(new Blob([new Uint8Array(bytes)], { type }));
        await window.gateway.uploadImage(image, window.keyring.sign);
        const { cid, width, height } = image;
        return { cid, width, height, type: image.type };
      } catch (e) {
        return e.code ?? String(e);
      }
    },
    { bytes: [...file], type },
  );

/** El color de la esquina superior izquierda de una imagen publicada. */
const corner = (cid) =>
  tab.evaluate(async (cid) => {
    const picture = await createImageBitmap(await window.gateway.image(cid));
    const context = Object.assign(document.createElement("canvas"), { width: 1 }).getContext("2d");
    context.drawImage(picture, 0, 0);
    const [r, , b] = context.getImageData(0, 0, 1, 1).data;
    return r > 200 && b < 60 ? "red" : b > 200 && r < 60 ? "blue" : "other";
  }, cid);

const uploads = () => requests.filter((r) => r.path.startsWith("/v1/media/") && r.method === "PUT");

try {
  await tab.evaluate(async () => {
    const pending = await window.keyring.create();
    pending.confirm(pending.phrase("es"));
    await pending.finish({ label: "prueba", passkey: false });
  });

  // Sin el perfil de color que pone Chromium, que pediría dibujarla de nuevo.
  const photo = Buffer.from(cleanImage(await drawing(60, 40, "image/jpeg")).bytes);
  const upright = await send(located(photo, 1), "image/jpeg");
  // No se ha vuelto a comprimir: es la misma sin el EXIF.
  const { cid } = cleanImage(photo);
  assert.deepEqual(upright, { cid, width: 60, height: 40, type: "image/jpeg" });
  console.log("✔ una foto con su lugar se sube sin él, sin perder calidad");

  const [{ permission, bytes }] = uploads();
  const event = JSON.parse(verifyEnvelope(permission.replace(/^Social /, "")));
  assert.equal(event.kind, "auth.request");
  assert.deepEqual(event.content, { nonce: cleanImage(bytes).digest, purpose: "media_upload" });
  console.log("✔ el permiso va firmado y es solo para esa imagen");

  // Con orientación 6 lo de la izquierda queda arriba, y con 8, abajo.
  for (const [orientation, color] of [
    [6, "red"],
    [8, "blue"],
  ]) {
    const turned = await send(located(photo, orientation), "image/jpeg");
    assert.deepEqual([turned.width, turned.height], [40, 60]);
    assert.equal(await corner(turned.cid), color);
  }
  console.log("✔ una foto girada se sube derecha");

  const wide = await send(await drawing(5000, 50, "image/png"), "image/png");
  assert.deepEqual([wide.width, wide.height, wide.type], [4096, 41, "image/png"]);
  const gif = Buffer.from("R0lGODlhAQABAIAAAP8AAP///ywAAAAAAQABAAACAkQBADs=", "base64");
  assert.equal((await send(gif, "image/gif")).type, "image/png");
  assert.equal(await send(Buffer.from("no soy una foto"), "image/jpeg"), "E_IMAGE_UNREADABLE");
  console.log("✔ una imagen enorme se reduce y otro formato se convierte");

  for (const { path, bytes } of uploads()) {
    checkImage(bytes, path.split("/").at(-1));
    assert.ok(!bytes.includes(PLACE) && !bytes.includes("Exif"));
  }
  assert.ok(requests.every((r) => !JSON.stringify([r.path, r.body, r.permission]).includes(PLACE)));
  console.log("✔ el lugar no sale del dispositivo");

  node.images.set(cid, node.images.get(wide.cid));
  const code = await tab.evaluate((c) => window.gateway.image(c).catch((e) => e.code), cid);
  assert.equal(code, "E_RESPONSE_INVALID");
  console.log("✔ no se acepta otra imagen en lugar de la pedida");

  await tab.evaluate(() => {
    const read = CanvasRenderingContext2D.prototype.getImageData;
    CanvasRenderingContext2D.prototype.getImageData = function (...area) {
      const pixels = read.apply(this, area);
      pixels.data[5] ^= 1;
      return pixels;
    };
  });
  assert.equal((await send(located(photo, 1), "image/jpeg")).cid, upright.cid);
  assert.equal(await send(located(photo, 6), "image/jpeg"), "E_IMAGE_CANVAS_BLOCKED");
  console.log("✔ si el navegador altera los dibujos, no se sube una foto estropeada");
} finally {
  await close();
}
