import { PHASE_DEVELOPMENT_SERVER } from "next/constants.js";
import type { NextConfig } from "next";

import { HEADERS } from "./security.ts";

/** Entrada del nodo en este mismo equipo (`docs/06` §11.10). Solo para desarrollo. */
const NODE = process.env["SOCIAL_WEB_NODE"] ?? "http://127.0.0.1:8790";
/** Pasarela en este mismo equipo. La usa el desarrollo y, también en producción, las páginas públicas. */
const GATEWAY = process.env["SOCIAL_WEB_GATEWAY"] ?? "http://127.0.0.1:8080";
const PROXIED = {
  [NODE]: ["list/:path*", "invites/:path*"],
  // Los archivos del mapa los sirve la propia web.
  [GATEWAY]: [
    "accounts/:path*",
    "events",
    "events/:path*",
    "feed",
    "feed/:path*",
    "following",
    "info",
    "media/:path*",
    "mine",
    "moderation/:path*",
    "zones/open",
  ],
};

export default function config(phase: string): NextConfig {
  return {
    reactStrictMode: true,
    poweredByHeader: false,
    // Las instrucciones para agentes son las del repositorio: Next no escribe las suyas.
    agentRules: false,
    experimental: { agentUpgrade: false },
    // Los paquetes del repositorio se publican como TypeScript.
    transpilePackages: ["@social/app", "@social/core", "@social/i18n", "@social/ui"],
    // Nadie más optimiza imágenes: no hay `next/image` ni la biblioteca nativa que pide.
    images: { unoptimized: true },
    headers: async () => [{ source: "/:path*", headers: HEADERS }],
    // En producción la app habla con el nodo por Tor (ADR-032, F1-T34), nunca a través de la
    // web: vería la dirección de quien se inscribe (I-4).
    rewrites: async () =>
      phase === PHASE_DEVELOPMENT_SERVER
        ? Object.entries(PROXIED).flatMap(([to, paths]) =>
            paths.map((path) => ({ source: `/v1/${path}`, destination: `${to}/v1/${path}` })),
          )
        : [],
  };
}
