// Un navegador de verdad (Chromium) con la app y un servidor de mentira, para probar la lista,
// las zonas y las imágenes.

import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { stripTypeScriptTypes } from "node:module";
import { fileURLToPath } from "node:url";

import { chromium } from "playwright";

const packages = fileURLToPath(new URL("../../", import.meta.url));
const FILE = /^\/(app|core)\/src\/(generated\/)?[a-z_-]+\.(ts|js|wasm)$/;

const page = `<!doctype html><meta charset="utf-8"><title>lista</title>
<script type="importmap">{"imports":{
  "@social/core":"/core/src/index.ts","@social/core/membership":"/core/src/membership.ts",
  "@social/core/zones":"/core/src/zones.ts","@social/core/images":"/core/src/images.ts"
}}</script>
<script type="module">
  import { createGatewayClient } from "/app/src/client.ts";
  import { prepareImage } from "/app/src/images.ts";
  import { createInvitations } from "/app/src/invitations.ts";
  import { createKeyring } from "/app/src/keyring.ts";
  import { createListMembership } from "/app/src/list.ts";
  import { createZoneFinder } from "/app/src/zones.ts";
  import { loadMembership } from "@social/core/membership";
  const node = (now) => ({ baseUrl: location.origin, now: () => now });
  window.keyring = createKeyring();
  window.membership = (now, witnesses) => createListMembership({ ...node(now), witnesses });
  window.invitations = (now, keys) => createInvitations({ ...node(now), ...keys });
  window.zones = (crowded) =>
    createZoneFinder({ baseUrl: location.origin, crowded: async () => crowded });
  window.gateway = createGatewayClient({ baseUrl: location.origin, witnesses: [] });
  window.prepareImage = prepareImage;
  window.loadMembership = loadMembership;
</script>`;

const json = (res, status, body) =>
  res.writeHead(status, { "content-type": "application/json" }).end(body);

/** Una respuesta de error del nodo. */
export const refuse = (status, code) => (res) =>
  json(res, status, JSON.stringify({ error: { code, message: "detalle" } }));

/** La respuesta a una entrada. */
export const answer = (res, body) => json(res, 200, body);

/** Los vectores del alta. */
export async function membershipVectors() {
  const url = new URL("../../../spec/vectors/membership.json", import.meta.url);
  const text = (await readFile(url)).toString();
  return { text, vectors: JSON.parse(text) };
}

/**
 * Un nodo de mentira. `node` es lo que contesta en cada momento: sus cortes, qué hace con una
 * entrada, los paquetes que guarda, los de zonas y las imágenes. `handle` atiende lo que empieza por `/v1/`.
 */
export function fakeNode() {
  const node = {
    cuts: {},
    deliver: undefined,
    boxes: new Map(),
    store: undefined,
    packs: new Map(),
    images: new Map(),
  };
  const requests = [];
  const handle = async (req, res) => {
    const path = req.url ?? "/";
    const chunks = [];
    for await (const chunk of req) chunks.push(chunk);
    const bytes = Buffer.concat(chunks);
    const name = path.split("/").at(-1);
    if (path.startsWith("/v1/zones/packs/")) {
      requests.push({ path });
      const pack = node.packs.get(path);
      if (pack === undefined) return void refuse(404, "E_NOT_FOUND")(res);
      res.writeHead(200, { "content-type": "application/octet-stream" }).end(pack);
      return;
    }
    if (path.startsWith("/v1/media/")) {
      requests.push({ path, method: req.method, permission: req.headers.authorization, bytes });
      if (req.method === "PUT") {
        node.images.set(name, bytes);
        res.writeHead(204).end();
      } else if (node.images.has(name)) {
        res.writeHead(200, { "content-type": "image/png" }).end(node.images.get(name));
      } else refuse(404, "E_NOT_FOUND")(res);
      return;
    }
    if (path.startsWith("/v1/invites/")) {
      requests.push({ path, method: req.method });
      if (req.method === "PUT") {
        if (node.store !== undefined) return void node.store(res);
        node.boxes.set(name, bytes);
        res.writeHead(204).end();
      } else if (node.boxes.has(name)) {
        const type = { "content-type": "application/octet-stream" };
        res.writeHead(200, type).end(node.boxes.get(name));
      } else refuse(404, "E_NOT_FOUND")(res);
      return;
    }
    const body = bytes.toString();
    requests.push({ path, body });
    if (path === "/v1/list/entries") {
      node.deliver(res, body);
      return;
    }
    const cut = node.cuts[name];
    if (cut === undefined) refuse(404, "E_NOT_FOUND")(res);
    else json(res, 200, JSON.stringify(cut));
  };
  return { node, requests, handle };
}

/** Una huella simulada, que siempre dice que sí. */
export async function virtualPasskey(context, tab) {
  const cdp = await context.newCDPSession(tab);
  await cdp.send("WebAuthn.enable");
  await cdp.send("WebAuthn.addVirtualAuthenticator", {
    options: {
      protocol: "ctap2",
      ctap2Version: "ctap2_1",
      transport: "internal",
      hasResidentKey: true,
      hasUserVerification: true,
      hasPrf: true,
      isUserVerified: true,
      automaticPresenceSimulation: true,
    },
  });
}

/** Abre la app con un nodo de mentira. */
export async function openApp() {
  const { node, requests, handle } = fakeNode();
  const server = createServer(async (req, res) => {
    const path = req.url ?? "/";
    if (path === "/") {
      res.writeHead(200, { "content-type": "text/html; charset=utf-8" }).end(page);
      return;
    }
    if (path.startsWith("/v1/")) {
      await handle(req, res);
      return;
    }
    if (!FILE.test(path)) {
      res.writeHead(404).end();
      return;
    }
    requests.push({ path });
    const body = await readFile(packages + path.slice(1));
    if (path.endsWith(".wasm")) {
      res.writeHead(200, { "content-type": "application/wasm" }).end(body);
      return;
    }
    const code = path.endsWith(".ts") ? stripTypeScriptTypes(body.toString()) : body;
    res.writeHead(200, { "content-type": "text/javascript; charset=utf-8" }).end(code);
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  const browser = await chromium.launch();
  const close = async () => {
    await browser.close();
    server.close();
  };
  try {
    const context = await browser.newContext();
    const tab = await context.newPage();
    tab.setDefaultTimeout(60_000);
    await virtualPasskey(context, tab);
    // Las passkeys necesitan un nombre, no una IP.
    await tab.goto(`http://localhost:${server.address().port}/`);
    await tab.waitForFunction(() => window.loadMembership !== undefined);
    /** Los cuerpos de las entradas enviadas. */
    const sent = () => requests.filter((r) => r.path === "/v1/list/entries").map((r) => r.body);
    return { tab, node, requests, sent, close };
  } catch (err) {
    await close();
    throw err;
  }
}
