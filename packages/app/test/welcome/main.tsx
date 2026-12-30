// La bienvenida con todo de verdad menos el nodo, que es de mentira, y el reloj, que lo pone la
// prueba en la dirección: `?now=…&witness=…&root=…`.
import { applyTheme, I18nProvider, loadTheme, type Theme } from "@social/ui";
import { StrictMode, useState } from "react";
import { createRoot } from "react-dom/client";

import {
  browserHomeZone,
  createInvitations,
  createKeyring,
  createListMembership,
  createZoneFinder,
} from "../../src/index.ts";
import { Welcome } from "../../src/welcome/index.tsx";
import "../../src/styles.css";

const query = new URLSearchParams(location.search);
const now = () => Number(query.get("now"));
const node = {
  baseUrl: location.origin,
  now,
  witnesses: [query.get("witness") ?? ""],
  inviteRootKey: query.get("root") ?? "",
};
const services = {
  keyring: createKeyring({ now }),
  invitations: createInvitations(node),
  membership: createListMembership(node),
  zones: createZoneFinder({ baseUrl: location.origin, crowded: () => Promise.resolve([]) }),
  homeZone: browserHomeZone(),
};

function App() {
  const [theme, setTheme] = useState<Theme>(loadTheme);
  const change = (next: Theme) => {
    applyTheme(next);
    setTheme(next);
  };
  return (
    <I18nProvider locale={query.get("lang") === "en" ? "en" : "es"}>
      <Welcome services={services} theme={theme} onTheme={change} now={now} />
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
