import { GatewayError } from "@social/app";

import { serverGateway } from "../../../reading.ts";

/** Una foto publicada, ya comprobada contra su `cid`, para las páginas que no usan JavaScript. */
export async function GET(
  _request: Request,
  { params }: RouteContext<"/foto/[cid]">,
): Promise<Response> {
  try {
    const gateway = await serverGateway();
    if (gateway === undefined) return new Response(null, { status: 404 });
    const photo = await gateway.image((await params).cid);
    return new Response(photo, {
      // Poco tiempo: si se borra o se bloquea, deja de verse pronto.
      headers: {
        "Content-Type": photo.type,
        "Cache-Control": "private, max-age=300",
        "X-Robots-Tag": "noindex",
      },
    });
  } catch (err) {
    if (!(err instanceof GatewayError)) throw err;
    return new Response(null, { status: err.retryable ? 503 : 404 });
  }
}
