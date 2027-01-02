// El panel de moderación con todo de verdad menos la pasarela.
import { I18nProvider } from "@social/ui";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { browserKeyStore, createGatewayClient, createKeyring } from "../../src/index.ts";
import { Moderation } from "../../src/moderation/index.tsx";
import "../../src/styles.css";

// `?days=…` adelanta el reloj, para ver vencer el permiso.
const days = Number(new URLSearchParams(location.search).get("days") ?? 0);
const now = () => Math.floor(Date.now() / 1000) + days * 86_400;

const services = {
  gateway: createGatewayClient({ baseUrl: location.origin, witnesses: [] }),
  keyring: createKeyring({ store: browserKeyStore("social-moderation"), now }),
};

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <I18nProvider locale="es">
        <Moderation services={services} now={now} />
      </I18nProvider>
    </StrictMode>,
  );
}
