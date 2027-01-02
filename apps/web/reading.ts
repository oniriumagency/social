import { readFile } from "node:fs/promises";

import { createGatewayClient, type GatewayClient } from "@social/app";
import type { Places } from "@social/app/public/read";
import type { Zone } from "@social/core/zones";
import { pickLocale, type Locale } from "@social/i18n";
import { headers } from "next/headers";

import { network } from "./app/network.ts";
import { loadCore, repoFile } from "./core.ts";

let zones: Promise<readonly Zone[]> | undefined;

/** Los nombres de las zonas, del mismo mapa que sirve esta web. */
function loadZones(): Promise<readonly Zone[]> {
  zones ??= readFile(repoFile("data/zones/catalog.json"), "utf8")
    .then((text) => JSON.parse(text) as readonly Zone[])
    .catch((err: unknown) => {
      zones = undefined;
      throw err;
    });
  return zones;
}

/** El idioma que pide el navegador. */
export async function requestLocale(): Promise<Locale> {
  const wanted = (await headers()).get("accept-language") ?? "";
  return pickLocale(wanted.split(",").map((part) => part.split(";")[0]?.trim() ?? ""));
}

/**
 * La pasarela, para las páginas que arma el servidor. Nada si esta versión no está conectada a
 * ninguna red. Con un intermediario propio delante (`SOCIAL_WEB_BEHIND_PROXY`), lleva la
 * dirección de quien pide, solo para el límite de frecuencia: no se guarda ni se escribe en
 * ningún registro (I-4). Sin él no lleva ninguna, porque la habría escrito quien pide.
 */
export async function serverGateway(): Promise<GatewayClient | undefined> {
  const sent = await headers();
  const host = sent.get("host") ?? "";
  const keys = network(host.replace(/:\d+$/, ""));
  if (keys === undefined) return undefined;
  await loadCore();
  return createGatewayClient({
    baseUrl: process.env["SOCIAL_WEB_GATEWAY"] ?? "http://127.0.0.1:8080",
    witnesses: keys.witnesses,
    forwardedFor:
      process.env["SOCIAL_WEB_BEHIND_PROXY"] === "true"
        ? (sent.get("x-forwarded-for") ?? undefined)
        : undefined,
  });
}

export async function places(): Promise<Places> {
  return { zones: await loadZones(), locale: await requestLocale() };
}

/** Una página de las que siguen, si la dirección la pide. */
export async function cursorOf(
  query: Promise<Record<string, string | string[] | undefined>>,
): Promise<string | undefined> {
  const { desde } = await query;
  return typeof desde === "string" ? desde : undefined;
}
