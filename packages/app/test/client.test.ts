// El cliente contra un servidor HTTP de verdad que contesta lo que cada prueba le pide, bien
// o mal. Los eventos salen de los vectores dorados.
import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import type { IncomingMessage, Server, ServerResponse } from "node:http";
import type { AddressInfo } from "node:net";

import { CoreError, eventId, initCore } from "@social/core";
import { afterEach, beforeAll, describe, expect, it } from "vitest";

import { GatewayError, createGatewayClient, createQueryClient, eventQuery } from "../src/index.ts";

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
  return createGatewayClient(timeoutMs === undefined ? { baseUrl } : { baseUrl, timeoutMs });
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
  const post = vectors.valid.map((v) => v.expect).find((e) => e.event.includes('"post.create"'));
  const other = vectors.valid.map((v) => v.expect).find((e) => !e.event.includes('"post.create"'));
  if (post === undefined || other === undefined) throw new Error("faltan vectores");

  it("pide una zona y entrega sus publicaciones, comprobadas", async () => {
    const urls: (string | undefined)[] = [];
    const client = await gateway((req, res) => {
      urls.push(req.url);
      answer(200, JSON.stringify({ events: [post.event], next: "ab" }))(req, res);
    });
    const page = await client.feed("z_1");
    expect(page).toEqual({ events: [JSON.parse(post.event)], next: "ab" });
    await client.feed("z&1", { cursor: "ab", limit: 5 });
    expect(urls).toEqual(["/v1/feed?zone=z_1", "/v1/feed?zone=z%261&cursor=ab&limit=5"]);
  });

  it("la última página no trae con qué seguir", async () => {
    const client = await gateway(answer(200, '{"events":[]}'));
    expect(await client.feed("z_1")).toEqual({ events: [] });
  });

  it("rechaza la página si algo no es una publicación auténtica", async () => {
    let body: unknown;
    const client = await gateway((req, res) => {
      answer(200, JSON.stringify(body))(req, res);
    });
    const forged = post.event.replace(/"sig":"../, '"sig":"00');
    for (const bad of [
      {},
      { events: [JSON.parse(post.event)] },
      { events: [post.event], next: 1 },
      { events: [post.event, forged] },
      { events: [other.event] },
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
      expect(() => createGatewayClient({ baseUrl })).toThrow(TypeError);
    }
    expect(createGatewayClient({ baseUrl: "https://example.org/x" }).baseUrl).toBe(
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
