// El inicio con todo de verdad menos la pasarela y el alta en la lista: `?zone=…&level=…&from=…`.
import { applyTheme, I18nProvider, loadTheme, type Theme } from "@social/ui";
import { StrictMode, useState } from "react";
import { createRoot } from "react-dom/client";

import type { HomeZone, ListStatus } from "../../src/index.ts";
import { createGatewayClient, createKeyring, createZoneFinder } from "../../src/index.ts";
import { Home } from "../../src/home/index.tsx";
import "../../src/styles.css";

const query = new URLSearchParams(location.search);
const baseUrl = location.origin;
const gateway = createGatewayClient({ baseUrl });
const keyring = createKeyring();
const services = {
  keyring,
  gateway,
  zones: createZoneFinder({ baseUrl, crowded: (signal) => gateway.openZones(signal) }),
};
const now = Math.floor(Date.now() / 1000);
const status: ListStatus = {
  level: query.get("level") === "1" ? 1 : 2,
  validFrom: now + Number(query.get("from") ?? -60),
  validUntil: now + 9_000_000,
  levelUntil: now + 9_000_000,
  renewAt: now + 500_000,
};
const zone: HomeZone = { id: query.get("zone") ?? "", level: 5, names: { es: "Mi zona" } };

let keys = await keyring.status();
if (keys === undefined) {
  const pending = await keyring.create();
  pending.confirm(pending.phrase("es"));
  keys = await pending.finish({ label: "prueba", passkey: false });
}
const { account } = keys;

function App() {
  const [theme, setTheme] = useState<Theme>(loadTheme);
  const change = (next: Theme) => {
    applyTheme(next);
    setTheme(next);
  };
  return (
    <I18nProvider locale="es">
      <Home {...{ services, account, status, zone, theme }} onTheme={change} />
    </I18nProvider>
  );
}

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}
