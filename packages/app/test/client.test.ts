// El cliente contra un servidor HTTP de verdad que contesta lo que cada prueba le pide, bien
// o mal. Los eventos salen de los vectores dorados.
import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import type { IncomingMessage, Server, ServerResponse } from "node:http";
import type { AddressInfo } from "node:net";

import { CoreError, eventId, initCore } from "@social/core";
import { afterEach, beforeAll, describe, expect, it } from "vitest";

import { createGatewayClient, createQueryClient, eventQuery, GatewayError } from "../src/index.ts";
import { person, type Person, proofsOf, witnesses } from "./people.ts";

const file = (path: string) => readFileSync(new URL(`../../../${path}`, import.meta.url));

const vectors = JSON.parse(file("spec/vectors/envelope.json").toString()) as {
  valid: { expect: { id: string; event: string } }[];
  invalid: { name: string; event: string; expect: { error: string } }[];
};
const [first, second] = vectors.valid.map((v) => v.expect);
if (first === undefined || second === undefined) throw new Error("faltan vectores");

const INFO = {
  gateway_version: "0.0.0",
  protocol_versions: [1],
  registry_keys: [],
  limits: { max_event_bytes: 16384, max_tags: 16 },
};

let server: Server | undefined;

beforeAll(() => initCore(file("packages/core/src/generated/social_core_bg.wasm")));
afterEach(() => {
  server?.closeAllConnections();
  server?.close();
});

type Handler = (req: IncomingMessage, res: ServerResponse) => void;

async function gateway(handler: Handler, timeoutMs?: number) {
  const started = createServer(handler);
  server = started;
  await new Promise<void>((ready) => started.listen(0, "127.0.0.1", ready));
  const { port } = started.address() as AddressInfo;
  const baseUrl = `http://127.0.0.1:${String(port)}`;
  const options = { baseUrl, witnesses };
  return createGatewayClient(timeoutMs === undefined ? options : { ...options, timeoutMs });
}

const answer =
  (status: number, body: string): Handler =>
  (_req, res) => {
    res.writeHead(status, { "content-type": "application/json" }).end(body);
  };

const apiError = (code: string) => JSON.stringify({ error: { code, message: "detalle" } });

async function failure(promise: Promise<unknown>): Promise<GatewayError> {
  const err: unknown = await promise.then(
    () => undefined,
    (e: unknown) => e,
  );
  if (!(err instanceof GatewayError))
    throw new Error("se esperaba un GatewayError", { cause: err });
  return err;
}

describe("recibir", () => {
  it("entrega un evento auténtico", async () => {
    const client = await gateway((req, res) => {
      expect(req.url).toBe(`/v1/events/${first.id}`);
      answer(200, first.event)(req, res);
    });
    expect(await client.event(first.id)).toEqual(JSON.parse(first.event));
  });

  it("rechaza todo evento que el núcleo rechaza", async () => {
    let body = "";
    const client = await gateway((req, res) => {
      answer(200, body)(req, res);
    });
    expect(vectors.invalid.length).toBeGreaterThan(10);
    for (const vector of vectors.invalid) {
      body = vector.event;
      const err = await failure(client.event(first.id));
      expect(err.code, vector.name).toBe("E_RESPONSE_INVALID");
      expect((err.cause as CoreError).code, vector.name).toBe(vector.expect.error);
    }
  });

  it("rechaza un evento auténtico que no es el pedido", async () => {
    const client = await gateway(answer(200, second.event));
    expect((await failure(client.event(first.id))).code).toBe("E_RESPONSE_INVALID");
  });

  it("entrega los datos de la pasarela, y rechaza los que no tienen su forma", async () => {
    let body: unknown = INFO;
    const client = await gateway((req, res) => {
      answer(200, JSON.stringify(body))(req, res);
    });
    expect(await client.info()).toEqual(INFO);
    for (const bad of [null, [], {}, { ...INFO, limits: {} }, { ...INFO, registry_keys: [1] }]) {
      body = bad;
      expect((await failure(client.info())).code).toBe("E_RESPONSE_INVALID");
    }
  });
});

describe("feed", () => {
  const now = Math.floor(Date.now() / 1000);
  const post = { id: "", event: "" };
  const counts = { id: "", level: 3, replies: 1, reposts: 0, likes: 3 };
  const full = { events: [""], posts: [counts], authors: [""], proofs: proofsOf() };
  /** Ana tiene perfil, y Leo publica. */
  let ana: Person;
  let leo: Person;
  let author = "";
  let grant = "";
  let revoke = "";
  let hide = "";
  let suspend = "";
  beforeAll(async () => {
    [ana, leo] = await Promise.all([person(), person()]);
    ({ account: author, grant } = ana);
    const at = 1_790_000_000;
    const sign = (who: Person, kind: string, content: Record<string, unknown>) =>
      who.keyring.sign({ kind, created_at: now - 60, tags: [], content });
    const zone = { id: "z_000000000000", mode: "home" };
    post.event = await sign(leo, "post.create", { text: "Hola", lang: "es", zone });
    counts.id = post.id = (JSON.parse(post.event) as { id: string }).id;
    full.events = [post.event];
    full.authors = [await sign(ana, "account.profile", { name: "Ana" })];
    full.proofs = proofsOf(ana, leo);
    revoke = await ana.keyring.revoke("0".repeat(64), at, ana.phrase);
    const draft = { reason: "scam", at } as const;
    const { keyring, phrase } = ana;
    hide = await keyring.moderate({ ...draft, target: post.id, action: "hide" }, phrase);
    suspend = await keyring.moderate({ ...draft, target: author, action: "suspend" }, phrase);
  });

  it("no enseña lo que los comprobantes no demuestran", async () => {
    let proofs: unknown = full.proofs;
    const client = await gateway((req, res) => {
      const path = req.url ?? "";
      const body = path.includes("/thread")
        ? { path: [post.event], replies: [], deleted: [], moderated: [] }
        : path.startsWith("/v1/accounts")
          ? { profile: full.authors[0], level: 3, followers: 0 }
          : { events: full.events };
      const { posts, authors } = full;
      answer(200, JSON.stringify({ posts, authors, ...body, proofs }))(req, res);
    });
    const seen = async () => {
      const [feed, thread, account] = await Promise.all([
        client.feed("z_1"),
        client.thread(post.id),
        client.account(author),
      ]);
      expect(thread.path).toEqual(feed.events);
      const info = feed.info.get(post.id);
      return [
        feed.events.length,
        info?.level,
        feed.authors.size,
        account.level,
        account.profile?.name,
      ];
    };
    // El nivel es el de la lista, diga lo que diga la pasarela.
    expect(await seen()).toEqual([1, 2, 1, 2, "Ana"]);
    proofs = proofsOf(ana);
    expect(await seen()).toEqual([0, undefined, 1, 2, "Ana"]);
    proofs = { ...full.proofs, entries: [ana.entry] };
    expect(await seen()).toEqual([0, undefined, 1, 2, "Ana"]);
    proofs = { ...full.proofs, grants: [leo.grant] };
    expect(await seen()).toEqual([1, 2, 0, 2, undefined]);
    // Lo que no se entiende, lo que no está confirmado y lo que no toca no estorban.
    const unsigned = JSON.parse(ana.entry) as Record<string, unknown>;
    delete unsigned["confirmation"];
    const entries = ["", "{}", JSON.stringify(unsigned), leo.entry];
    proofs = { grants: ["{", post.event, ...full.proofs.grants], entries };
    expect(await seen()).toEqual([1, 2, 0, undefined, undefined]);
    for (const bad of [undefined, null, {}, { grants: [] }, { grants: [1], entries: [] }]) {
      proofs = bad;
      expect((await failure(client.feed("z_1"))).code).toBe("E_RESPONSE_INVALID");
      expect((await failure(client.thread(post.id))).code).toBe("E_RESPONSE_INVALID");
      expect((await failure(client.account(author))).code).toBe("E_RESPONSE_INVALID");
    }
  });

  it("una conversación solo trae publicaciones, y las lápidas aparte", async () => {
    let body: unknown;
    const urls: (string | undefined)[] = [];
    const client = await gateway((req, res) => {
      urls.push(req.url);
      answer(200, JSON.stringify(body))(req, res);
    });
    const { posts, authors, proofs } = full;
    const none = { replies: [], deleted: [], moderated: [] };
    const thread = { path: [post.event], ...none, posts, authors, proofs };
    body = thread;
    const page = await client.thread("ab/c", { limit: 5 });
    expect(page.path).toEqual([JSON.parse(post.event)]);
    expect(urls).toEqual(["/v1/events/ab%2Fc/thread?limit=5"]);
    body = { ...thread, moderated: [hide] };
    expect((await client.thread("a")).moderated).toMatchObject([
      { target: post.id, action: "hide", reason: "scam", createdAt: 1_790_000_000 },
    ]);
    for (const bad of [
      { ...thread, moderated: undefined },
      { ...thread, moderated: [post.event] },
      { ...thread, moderated: [hide.replace('"scam"', '"spam"')] },
      { ...thread, path: undefined },
      { ...thread, replies: full.authors },
      { ...thread, deleted: [post.event] },
    ]) {
      body = bad;
      expect((await failure(client.thread("a"))).code).toBe("E_RESPONSE_INVALID");
    }
  });

  it("lo propio se pide con un permiso que solo sirve para eso", async () => {
    let body: unknown = { likes: ["a"], reposts: [{ id: "b", target: "c" }] };
    let header: string | undefined;
    const client = await gateway((req, res) => {
      header = req.headers.authorization;
      answer(200, JSON.stringify(body))(req, res);
    });
    const asked: unknown[] = [];
    const sign = (event: { created_at: number; content: Record<string, unknown> }) => {
      asked.push([event.content["purpose"], event.created_at]);
      return Promise.resolve("firmado");
    };
    expect(await client.mine(sign, 1_790_000_000)).toEqual(body);
    expect([asked, header]).toEqual([[["read_mine", 1_790_000_000]], "Social firmado"]);
    for (const bad of [null, {}, { likes: [1], reposts: [] }, { likes: [], reposts: [{}] }]) {
      body = bad;
      expect((await failure(client.mine(sign, 1))).code).toBe("E_RESPONSE_INVALID");
    }
  });

  it("a quién se sigue y lo que publican, también con su propio permiso", async () => {
    let body: unknown = { accounts: ["a"] };
    const urls: (string | undefined)[] = [];
    const client = await gateway((req, res) => {
      urls.push(req.url);
      answer(200, JSON.stringify(body))(req, res);
    });
    const purposes: unknown[] = [];
    const sign = (event: { content: Record<string, unknown> }) => {
      purposes.push(event.content["purpose"]);
      return Promise.resolve("firmado");
    };
    expect(await client.following(sign, 1)).toEqual(["a"]);
    body = { ...full, reposted: [post.event], next: "ab" };
    const page = await client.followingFeed(sign, 1, { limit: 5 });
    expect([page.events, page.reposted, page.next]).toEqual([
      [JSON.parse(post.event)],
      [JSON.parse(post.event)],
      "ab",
    ]);
    expect(purposes).toEqual(["read_following", "read_following_feed"]);
    expect(urls).toEqual(["/v1/following", "/v1/feed/following?limit=5"]);
    for (const bad of [full, { ...full, reposted: full.authors }, { ...full, reposted: [""] }]) {
      body = bad;
      expect((await failure(client.followingFeed(sign, 1))).code).toBe("E_RESPONSE_INVALID");
    }
    body = { accounts: [1] };
    expect((await failure(client.following(sign, 1))).code).toBe("E_RESPONSE_INVALID");
  });

  it("de una cuenta solo entrega lo que firmó ella", async () => {
    let body: unknown = { profile: full.authors[0], followers: 3, proofs: full.proofs };
    const client = await gateway((req, res) => {
      answer(200, JSON.stringify(body))(req, res);
    });
    expect(await client.account(author)).toMatchObject({
      profile: { account: author, name: "Ana", createdAt: now - 60 },
      level: 2,
      followers: 3,
    });
    expect((await failure(client.account("0".repeat(64)))).code).toBe("E_RESPONSE_INVALID");
    const { proofs } = full;
    body = { followers: 0, proofs: proofsOf() };
    expect(await client.account(author)).toEqual({ followers: 0 });
    body = { followers: 0, suspended: suspend, proofs };
    expect((await client.account(author)).suspended).toMatchObject({ reason: "scam" });
    // La suspensión de otra cuenta, u otra acción, no vale.
    expect((await failure(client.account("0".repeat(64)))).code).toBe("E_RESPONSE_INVALID");
    for (const bad of [
      null,
      {},
      { followers: 0, suspended: hide, proofs },
      { followers: 0, suspended: 1, proofs },
      { followers: -1, proofs },
      { followers: 0, profile: 1, proofs },
      { followers: 0, profile: post.event, proofs },
    ]) {
      body = bad;
      expect((await failure(client.account(author))).code).toBe("E_RESPONSE_INVALID");
    }
    const { account } = JSON.parse(post.event) as { account: string };
    body = { ...full, reposted: [] };
    expect((await client.accountEvents(account)).events).toHaveLength(1);
    expect((await failure(client.accountEvents(author))).code).toBe("E_RESPONSE_INVALID");
  });

  it("los reportes se leen y se descartan con su permiso, y cada cosa es la que dice", async () => {
    let body: unknown;
    const urls: unknown[] = [];
    let header: string | undefined;
    const client = await gateway((req, res) => {
      header = req.headers.authorization;
      urls.push([req.method, req.url]);
      answer(200, JSON.stringify(body))(req, res);
    });
    const asked: unknown[] = [];
    const sign = (event: { content: Record<string, unknown> }) => {
      asked.push(event.content);
      return Promise.resolve("firmado");
    };
    const about = { people: 3, reasons: { spam: 1, scam: 2, nuevo: 1 }, notes: ["Ojo"], since: 5 };
    const item = { ...about, target: post.id, post: post.event };
    const person = { ...about, target: author, profile: full.authors[0] };
    body = { items: [item, person], waiting: 7 };
    const { items, waiting } = await client.reports(sign, 1);
    expect(waiting).toBe(7);
    const { account } = JSON.parse(post.event) as { account: string };
    expect(items[0]).toMatchObject({ account, post: { id: post.id }, people: 3, notes: ["Ojo"] });
    expect(items[0]?.reasons).toEqual([
      { reason: "scam", people: 2 },
      { reason: "spam", people: 1 },
    ]);
    const { id } = JSON.parse(full.authors[0] ?? "") as { id: string };
    expect(items[1]).toMatchObject({ account: author, profile: { name: "Ana", id } });
    for (const bad of [
      null,
      { items: [] },
      { items: [null], waiting: 1 },
      { items: [{ ...item, target: author }], waiting: 1 },
      { items: [{ ...item, target: "a" }], waiting: 1 },
      { items: [{ ...item, profile: full.authors[0] }], waiting: 1 },
      { items: [{ ...item, notes: [1] }], waiting: 1 },
    ]) {
      body = bad;
      expect((await failure(client.reports(sign, 1))).code).toBe("E_RESPONSE_INVALID");
    }

    body = { actions: [{ action: hide, post: post.event }, { action: suspend }], next: "ab" };
    const page = await client.moderation(sign, 1, { limit: 5 });
    expect(page.next).toBe("ab");
    expect(page.actions).toMatchObject([
      { action: { action: "hide" }, post: { id: post.id } },
      { action: { action: "suspend", target: author } },
    ]);
    for (const bad of [
      {},
      { actions: [hide] },
      { actions: [{ action: suspend, post: post.event }] },
    ]) {
      body = bad;
      expect((await failure(client.moderation(sign, 1))).code).toBe("E_RESPONSE_INVALID");
    }

    expect(asked.slice(0, 1)).toMatchObject([{ purpose: "read_reports" }]);
    expect(asked.at(-1)).toMatchObject({ purpose: "read_moderation" });
    urls.length = 0;
    await client.dismissReports(post.id, "firmado a mano");
    expect(header).toBe("Social firmado a mano");
    expect(urls).toEqual([["DELETE", `/v1/moderation/reports/${post.id}`]]);
  });

  it("los permisos de una cuenta: todas las páginas, y solo lo que firmó ella", async () => {
    let bodies: unknown[] = [{ events: [grant], next: "ab" }, { events: [revoke] }];
    const urls: (string | undefined)[] = [];
    const client = await gateway((req, res) => {
      urls.push(req.url);
      const body = bodies.length > 1 ? bodies.shift() : bodies[0];
      answer(200, JSON.stringify(body))(req, res);
    });
    const kinds = (await client.devices(author)).map((e) => e.kind);
    expect(kinds).toEqual(["device.grant", "device.revoke"]);
    const path = `/v1/accounts/${author}/devices?limit=50`;
    expect(urls).toEqual([path, `${path.replace("limit=50", "cursor=ab&limit=50")}`]);
    for (const bad of [
      null,
      {},
      { events: [grant], next: 1 },
      { events: full.authors },
      // Una pasarela que nunca termina no deja una lista a medias.
      { events: [], next: "ab" },
    ]) {
      bodies = [bad];
      expect((await failure(client.devices(author))).code).toBe("E_RESPONSE_INVALID");
    }
    bodies = [{ events: [grant] }];
    expect((await failure(client.devices("0".repeat(64)))).code).toBe("E_RESPONSE_INVALID");
  });

  it("pide una zona y entrega sus publicaciones, comprobadas", async () => {
    const urls: (string | undefined)[] = [];
    const client = await gateway((req, res) => {
      urls.push(req.url);
      answer(200, JSON.stringify({ ...full, next: "ab" }))(req, res);
    });
    const page = await client.feed("z_1");
    const { events, info, authors, next } = page;
    expect({ events, next }).toEqual({ events: [JSON.parse(post.event)], next: "ab" });
    expect(info.get(post.id)).toEqual({ level: 2, replies: 1, reposts: 0, likes: 3 });
    expect(authors.get(author)?.name).toBe("Ana");
    await client.feed("z&1", { cursor: "ab", limit: 5 });
    expect(urls).toEqual(["/v1/feed?zone=z_1", "/v1/feed?zone=z%261&cursor=ab&limit=5"]);
  });

  it("la última página no trae con qué seguir", async () => {
    const client = await gateway(answer(200, JSON.stringify({ ...full, events: [] })));
    expect(await client.feed("z_1")).not.toHaveProperty("next");
  });

  it("rechaza la página si algo no es una publicación auténtica", async () => {
    let body: unknown;
    const client = await gateway((req, res) => {
      answer(200, JSON.stringify(body))(req, res);
    });
    const forged = post.event.replace(/"sig":"../, '"sig":"00');
    for (const bad of [
      {},
      { events: [post.event] },
      { ...full, events: [JSON.parse(post.event)] },
      { ...full, next: 1 },
      { ...full, events: [post.event, forged] },
      { ...full, events: full.authors },
      { ...full, authors: [post.event] },
      { ...full, posts: [null] },
      { ...full, posts: [{ ...counts, likes: -1 }] },
    ]) {
      body = bad;
      expect((await failure(client.feed("z_1"))).code).toBe("E_RESPONSE_INVALID");
    }
  });

  it("da todas las zonas abiertas de una vez", async () => {
    let body = '{"zones":["z_1","z_2"]}';
    const client = await gateway((req, res) => {
      expect(req.url).toBe("/v1/zones/open");
      answer(200, body)(req, res);
    });
    expect(await client.openZones()).toEqual(["z_1", "z_2"]);
    body = '{"zones":[1]}';
    expect((await failure(client.openZones())).code).toBe("E_RESPONSE_INVALID");
  });
});

describe("publicar", () => {
  it("envía los bytes canónicos y dice si era nuevo", async () => {
    let status = 201;
    const bodies: string[] = [];
    const client = await gateway((req, res) => {
      expect(req.method).toBe("POST");
      let text = "";
      req.setEncoding("utf8").on("data", (part: string) => (text += part));
      req.on("end", () => {
        bodies.push(text);
        answer(status, JSON.stringify({ id: eventId(text) }))(req, res);
      });
    });
    expect(await client.publish(first.event)).toEqual({ id: first.id, isNew: true });
    status = 200;
    expect(await client.publish(first.event)).toEqual({ id: first.id, isNew: false });
    expect(bodies).toEqual([first.event, first.event]);
  });

  it("no envía un evento mal firmado", async () => {
    let calls = 0;
    const client = await gateway(() => {
      calls += 1;
    });
    const forged = first.event.replace(/"sig":"../, '"sig":"00');
    await expect(client.publish(forged)).rejects.toThrow(CoreError);
    expect(calls).toBe(0);
  });

  it("no da por publicado lo que la pasarela confirma con otro identificador", async () => {
    const client = await gateway(answer(201, JSON.stringify({ id: second.id })));
    expect((await failure(client.publish(first.event))).code).toBe("E_RESPONSE_INVALID");
  });
});

describe("fallos", () => {
  it.each([
    [400, apiError("E_CLOCK_SKEW"), "E_CLOCK_SKEW", false],
    [503, apiError("E_LEVEL_UNAVAILABLE"), "E_LEVEL_UNAVAILABLE", true],
    [429, apiError("E_RATE_LIMITED"), "E_RATE_LIMITED", true],
    [429, apiError("E_DEL_FUTURO"), "E_DEL_FUTURO", true],
    [502, "<html>proxy</html>", "E_RESPONSE_INVALID", true],
    [400, apiError("<b>texto</b>"), "E_RESPONSE_INVALID", false],
  ])("%i %s", async (status, body, code, retryable) => {
    const client = await gateway(answer(status, body));
    const err = await failure(client.info());
    expect([err.code, err.retryable]).toEqual([code, retryable]);
    // El texto del servidor no llega a la interfaz.
    expect(err.message).toBe(code);
  });

  it("no sigue redirecciones", async () => {
    const client = await gateway((_req, res) => {
      res.writeHead(302, { location: "/otro" }).end();
    });
    expect((await failure(client.info())).code).toBe("E_NETWORK");
  });

  it("corta una respuesta enorme", async () => {
    const client = await gateway(answer(200, " ".repeat(1024 * 1024 + 1)));
    expect((await failure(client.info())).code).toBe("E_RESPONSE_INVALID");
  });

  it("no espera para siempre", async () => {
    const client = await gateway(() => undefined, 50);
    const err = await failure(client.info());
    expect([err.code, err.retryable]).toEqual(["E_TIMEOUT", true]);
  });

  it("cancelar no es un fallo de la pasarela", async () => {
    const client = await gateway(() => undefined);
    const cancel = new AbortController();
    const pending = client.info(cancel.signal);
    cancel.abort();
    await expect(pending).rejects.toHaveProperty("name", "AbortError");
  });

  it("exige https, salvo en el mismo equipo", () => {
    for (const baseUrl of [
      "http://example.org",
      "http://localhost.example.org",
      "ftp://localhost",
    ]) {
      expect(() => createGatewayClient({ baseUrl, witnesses })).toThrow(TypeError);
    }
    expect(createGatewayClient({ baseUrl: "https://example.org/x", witnesses }).baseUrl).toBe(
      "https://example.org",
    );
  });
});

describe("caché", () => {
  it("no vuelve a pedir lo que ya tiene", async () => {
    let calls = 0;
    const client = await gateway((req, res) => {
      calls += 1;
      answer(200, first.event)(req, res);
    });
    const cache = createQueryClient();
    const query = eventQuery(client, first.id);
    const both = await Promise.all([cache.fetchQuery(query), cache.fetchQuery(query)]);
    expect(both[0]).toBe(both[1]);
    await cache.fetchQuery(query);
    expect(calls).toBe(1);
  });

  it("no guarda ni repite un evento falso", async () => {
    let calls = 0;
    const client = await gateway((req, res) => {
      calls += 1;
      answer(200, second.event)(req, res);
    });
    const cache = createQueryClient();
    const query = eventQuery(client, first.id);
    const err = await failure(cache.fetchQuery(query));
    expect(err.code).toBe("E_RESPONSE_INVALID");
    expect(cache.getQueryData(query.queryKey)).toBeUndefined();
    expect(calls).toBe(1);
  });

  it("repite si la pasarela falló un momento", async () => {
    let calls = 0;
    const client = await gateway((req, res) => {
      calls += 1;
      (calls === 1 ? answer(503, apiError("E_LEVEL_UNAVAILABLE")) : answer(200, first.event))(
        req,
        res,
      );
    });
    const cache = createQueryClient();
    const event = await cache.fetchQuery({ ...eventQuery(client, first.id), retryDelay: 1 });
    expect([event.id, calls]).toEqual([first.id, 2]);
  });
});
