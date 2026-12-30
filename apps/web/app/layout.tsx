import type { Metadata, Viewport } from "next";
import type { ReactNode } from "react";

import "@social/app/styles.css";

export const metadata: Metadata = {
  title: "Social",
  referrer: "no-referrer",
};

export const viewport: Viewport = { colorScheme: "light dark" };

export default function Layout(props: { children: ReactNode }) {
  return (
    // `theme.js` cambia estos atributos antes de que React arranque.
    <html lang="es" suppressHydrationWarning>
      <head>
        {/* Bloquea a propósito: así la página se pinta ya con el color escogido (ADR-049). Es un
            archivo y no un script en línea por la CSP (`docs/10` §2). */}
        <script src="/theme.js" />
      </head>
      <body>{props.children}</body>
    </html>
  );
}
