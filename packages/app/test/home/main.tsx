// El inicio con todo de verdad menos la pasarela y el alta en la lista: `?zone=…&level=…&from=…`.
import { applyTheme, I18nProvider, loadTheme, type Theme } from "@social/ui";
import { StrictMode, useState } from "react";
import { createRoot } from "react-dom/client";

import init, { testListing, testWitness } from "../../../core/src/generated/social_testing.js";
import type { HomeZone, ListStatus } from "../../src/index.ts";
import {
  browserHidden,
  browserHomeZone,
  createGatewayClient,
  createKeyring,
  createZoneFinder,
} from "../../src/index.ts";
import { Home } from "../../src/home/index.tsx";
import "../../src/styles.css";

const query = new URLSearchParams(location.search);
const baseUrl = location.origin;
await init();
const gateway = createGatewayClient({ baseUrl, witnesses: [testWitness()] });
const keyring = createKeyring();
const homeZone = browserHomeZone();
let inviter = query.get("inviter") ?? undefined;
const services = {
  homeZone,
  hidden: browserHidden(),
  invitations: {
    inviter: () => Promise.resolve(inviter),
    forgetInviter: () => {
      inviter = undefined;
      return Promise.resolve();
    },
  },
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
const fixed: HomeZone = { id: query.get("zone") ?? "", level: 5, names: { es: "Mi zona" } };
homeZone.save(fixed);

let keys = await keyring.status();
if (keys === undefined) {
  const pending = await keyring.create();
  const phrase = pending.phrase("es");
  pending.confirm(phrase);
  // Solo aquí, con una cuenta inventada: la prueba hace de otro navegador suyo.
  sessionStorage.setItem("prueba", phrase);
  keys = await pending.finish({ label: "prueba", passkey: false });
  const entry = testListing(phrase, 2, now - 86_400);
  await fetch("/v1/prueba", { method: "POST", body: entry });
}
const { account } = keys;
// La prueba firma con esta cuenta lo que haría otro navegador suyo.
Object.assign(globalThis, { firmar: keyring.sign });

function App() {
  const [zone, setZone] = useState(fixed);
  const reload = () => {
    setZone(homeZone.load() ?? fixed);
    return Promise.resolve();
  };
  const [theme, setTheme] = useState<Theme>(loadTheme);
  const change = (next: Theme) => {
    applyTheme(next);
    setTheme(next);
  };
  return (
    <I18nProvider locale="es">
      <Home {...{ services, account, status, zone, reload, theme }} onTheme={change} />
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
