import { readFile } from "node:fs/promises";

import { initCore, pageNonce } from "@social/core";
import { NextResponse, type NextRequest } from "next/server";

import { contentPolicy, NONCE_HEADER } from "./security.ts";

const CORE = new URL("../../packages/core/src/generated/social_core_bg.wasm", import.meta.url);

let core: Promise<void> | undefined;

/** El núcleo se lee del disco una vez. Si falla, la siguiente petición lo vuelve a intentar. */
function loadCore(): Promise<void> {
  core ??= readFile(CORE)
    .then((bytes) => initCore(new Uint8Array(bytes)))
    .catch((err: unknown) => {
      core = undefined;
      throw err;
    });
  return core;
}

/** Le pone a cada página su política de contenido. Sin ella, no se sirve. */
export async function proxy(request: NextRequest): Promise<NextResponse> {
  await loadCore();
  const nonce = pageNonce();
  const policy = contentPolicy(nonce, process.env.NODE_ENV === "development");
  const headers = new Headers(request.headers);
  headers.set(NONCE_HEADER, nonce);
  // De aquí lo saca Next para sus propios scripts.
  headers.set("Content-Security-Policy", policy);
  const response = NextResponse.next({ request: { headers } });
  response.headers.set("Content-Security-Policy", policy);
  return response;
}

export const config = { matcher: "/((?!_next/static/|v1/).*)" };
