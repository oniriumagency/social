import { describe, expect, it } from "vitest";

import type { AccountInfo, ThreadPage, TimelinePage } from "../src/client.ts";
import { GatewayError } from "../src/errors.ts";
import type { SignedEvent } from "../src/events.ts";
import type { ModAction } from "../src/mod-actions.ts";
import { readAccount, readThread } from "../src/public/read.ts";

const id = (n: number) => n.toString(16).padStart(64, "0");
const [ANA, LEO] = [id(1000), id(2000)];

/** Un evento con la forma que entrega el cliente, que ya lo comprobó. */
const event = (n: number, account: string, kind: string, content: object) =>
  ({
    id: id(n),
    account,
    signer: account,
    created_at: n,
    kind,
    tags: [],
    content,
    sig: "",
  }) as unknown as SignedEvent;
const post = (n: number, account: string, zone = "z_1", to?: number, root = 1) =>
  event(n, account, "post.create", {
    text: `t${String(n)}`,
    lang: "es",
    zone: { id: zone, mode: "home" },
    ...(to === undefined ? {} : { reply_to: id(to), root: id(root) }),
  });
const erase = (n: number, account: string) =>
  event(900 + n, account, "post.delete", { target: id(n) });

const zones = [
  { id: "z_1", level: 3, names: { es: "Bogotá" }, source: "admin" },
  { id: "z_2", level: 3, names: { es: "Cali" }, source: "admin" },
] as const;
const places = { zones, locale: "es" };
const around = { info: new Map(), authors: new Map() };

const thread = (page: Partial<ThreadPage>, asked = 1) =>
  readThread(
    {
      thread: () =>
        Promise.resolve({ path: [], replies: [], deleted: [], moderated: [], ...around, ...page }),
    },
    places,
    id(asked),
  );

describe("conversación pública", () => {
  it("junta la primera con sus respuestas, en orden y con a quién responden", async () => {
    const replies = [post(4, ANA, "z_2", 9), post(3, LEO, "z_1", 2), post(2, ANA, "z_1", 1)];
    const view = await thread({ path: [post(1, ANA)], replies, next: "ab" });
    expect(view?.root).toMatchObject({ post: { text: "t1", mode: "home" }, place: "Bogotá" });
    expect(view?.replies.map((r) => [r.post.text, r.post.mode, r.place])).toEqual([
      ["t2", "home", undefined],
      ["t3", "home", undefined],
      ["t4", "remote", "Cali"],
    ]);
    expect(view?.replies.map((r) => r.answers)).toMatchObject([
      undefined,
      { account: ANA },
      "missing",
    ]);
    expect([view?.absent, view?.next]).toEqual([undefined, "ab"]);
  });

  it("no cuela lo de otra conversación ni deja borrar lo ajeno (I-9)", async () => {
    const replies = [post(3, LEO, "z_1", 1), post(5, LEO, "z_1", 7, 7)];
    const deleted = [erase(1, LEO), erase(3, LEO)];
    const view = await thread({ path: [post(1, ANA)], replies, deleted });
    expect(view?.root?.post.text).toBe("t1");
    expect(view?.replies).toEqual([]);
  });

  it("lo de una zona que este mapa no conoce no es de lejos", async () => {
    const replies = [post(2, LEO, "z_9", 1)];
    const view = await thread({ path: [post(1, ANA, "z_9")], replies });
    expect([view?.root?.post.mode, view?.replies[0]?.post.mode]).toEqual(["home", "home"]);
  });

  it("dice por qué falta la primera", async () => {
    expect((await thread({ deleted: [erase(1, ANA)] }))?.absent).toBe("gone");
    expect((await thread({}))?.absent).toBe("missing");
    const hidden = { target: id(1), action: "hide", reason: "spam" } as ModAction;
    expect((await thread({ moderated: [hidden] }))?.absent).toEqual({
      action: "hide",
      reason: "spam",
    });
    // Abierta desde una respuesta.
    const answer = await thread({ path: [post(2, ANA, "z_1", 1)], deleted: [erase(1, LEO)] }, 2);
    expect([answer?.rootId, answer?.absent, answer?.replies.length]).toEqual([id(1), "gone", 1]);
  });

  it("nada si no existe; los demás fallos se dicen", async () => {
    const failing = (code: "E_NOT_FOUND" | "E_NETWORK") => ({
      thread: () => Promise.reject(new GatewayError(code, false)),
    });
    expect(await readThread(failing("E_NOT_FOUND"), places, id(1))).toBeUndefined();
    await expect(readThread(failing("E_NETWORK"), places, id(1))).rejects.toThrow(GatewayError);
    // Una dirección mal escrita ni se pregunta.
    expect(await readThread(failing("E_NETWORK"), places, "../info")).toBeUndefined();
  });
});

describe("cuenta pública", () => {
  it("lo que publica y republica ella, y nada de otros", async () => {
    const repost = event(5, ANA, "post.repost", { target: id(1) });
    const page: TimelinePage = {
      events: [repost, post(4, ANA), post(3, LEO)],
      reposted: [post(1, LEO)],
      next: undefined,
      ...around,
    } as unknown as TimelinePage;
    const about: AccountInfo = {
      profile: { account: ANA, name: "Ana", bio: "", avatar: undefined, createdAt: 1 },
      level: 2,
      followers: 3,
      suspended: undefined,
    };
    const view = await readAccount(
      { account: () => Promise.resolve(about), accountEvents: () => Promise.resolve(page) },
      places,
      ANA,
    );
    expect(view).toMatchObject({ author: { name: "Ana" }, level: 2, followers: 3 });
    expect(view?.posts.map((p) => [p.post.text, p.author.account, p.by?.account])).toEqual([
      ["t1", LEO, ANA],
      ["t4", ANA, undefined],
    ]);
  });
});
