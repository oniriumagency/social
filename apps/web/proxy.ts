import { pageNonce } from "@social/core";
import { NextResponse, type NextRequest } from "next/server";

import { loadCore } from "./core.ts";
import { contentPolicy, NONCE_HEADER } from "./security.ts";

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
