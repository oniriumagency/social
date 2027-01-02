/** Cabeceras de seguridad de la web (`docs/10` §2, ADR-064). */

/** Con esta cabecera llega a las páginas el valor de su política. */
export const NONCE_HEADER = "x-nonce";

/** Las que lleva toda respuesta, también los archivos. */
export const HEADERS = [
  // Los navegadores la ignoran sin HTTPS, así que no molesta en `localhost`.
  { key: "Strict-Transport-Security", value: "max-age=63072000" },
  { key: "X-Content-Type-Options", value: "nosniff" },
  { key: "Referrer-Policy", value: "no-referrer" },
  // Aislamiento de origen cruzado: ninguna otra web comparte proceso con esta ni usa lo suyo.
  { key: "Cross-Origin-Opener-Policy", value: "same-origin" },
  { key: "Cross-Origin-Embedder-Policy", value: "require-corp" },
  { key: "Cross-Origin-Resource-Policy", value: "same-origin" },
  {
    key: "Permissions-Policy",
    value: [
      "geolocation=(self)",
      "publickey-credentials-create=(self)",
      "publickey-credentials-get=(self)",
      ...["camera", "display-capture", "microphone", "payment", "serial", "usb"].map(
        (name) => `${name}=()`,
      ),
    ].join(", "),
  },
];

/**
 * Política de contenido de una página: solo se ejecuta lo que lleva el valor de esta respuesta,
 * y nada se pide fuera. En desarrollo, Next necesita `eval` y estilos en línea.
 */
export function contentPolicy(nonce: string, development: boolean): string {
  return [
    "default-src 'none'",
    `script-src 'nonce-${nonce}' 'strict-dynamic' 'wasm-unsafe-eval'${development ? " 'unsafe-eval'" : ""}`,
    `style-src 'self'${development ? " 'unsafe-inline'" : ""}`,
    "img-src 'self' blob:",
    "font-src 'self'",
    "connect-src 'self'",
    "base-uri 'none'",
    "form-action 'none'",
    "frame-ancestors 'none'",
    // Ningún texto se convierte en código o HTML, salvo por la regla de Next para cargar lo suyo.
    ...(development ? [] : ["require-trusted-types-for 'script'", "trusted-types nextjs"]),
  ].join("; ");
}
