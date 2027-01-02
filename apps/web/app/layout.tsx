import type { Metadata, Viewport } from "next";
import { headers } from "next/headers";
import type { ReactNode } from "react";

import "@social/app/styles.css";

import { requestLocale } from "../reading.ts";
import { NONCE_HEADER } from "../security.ts";

export const metadata: Metadata = {
  title: "Social",
  referrer: "no-referrer",
};

export const viewport: Viewport = { colorScheme: "light dark" };

export default async function Layout(props: { children: ReactNode }) {
  // Leerlo hace que cada página se genere al pedirla, con su propio valor.
  const nonce = (await headers()).get(NONCE_HEADER) ?? undefined;
  return (
    // `theme.js` cambia estos atributos antes de que React arranque.
    <html lang={await requestLocale()} suppressHydrationWarning>
      <head>
        {/* Bloquea a propósito: así la página se pinta ya con el color escogido (ADR-049). Es un
            archivo y no un script en línea por la CSP (`docs/10` §2). */}
        <script src="/theme.js" nonce={nonce} />
      </head>
      <body>{props.children}</body>
    </html>
  );
}
