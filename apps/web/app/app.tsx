"use client";

import {
  browserHomeZone,
  createInvitations,
  createKeyring,
  createListMembership,
  createZoneFinder,
} from "@social/app";
import { Closed, Welcome, type WelcomeServices } from "@social/app/welcome";
import { pickLocale, type Locale } from "@social/i18n";
import { applyTheme, I18nProvider, loadTheme, saveTheme, type Theme } from "@social/ui";
import { useEffect, useState } from "react";

import { network } from "./network.ts";

interface Device {
  locale: Locale;
  theme: Theme;
  /** Falta si esta versión no está conectada a ninguna red. */
  services: WelcomeServices | undefined;
}

/** Lo que solo se sabe en el navegador. */
function open(): Device {
  const { hostname, origin } = window.location;
  const keys = network(hostname);
  return {
    locale: pickLocale(navigator.languages),
    theme: loadTheme(),
    services: keys && {
      keyring: createKeyring(),
      invitations: createInvitations({ ...keys, baseUrl: origin }),
      membership: createListMembership({ ...keys, baseUrl: origin }),
      // El catálogo lo sirve la propia web. En la bienvenida aún no se publica: no hace falta
      // saber qué zonas tienen gente.
      zones: createZoneFinder({ baseUrl: origin, crowded: () => Promise.resolve([]) }),
      homeZone: browserHomeZone(),
    },
  };
}

export function App() {
  const [device, setDevice] = useState<Device>();
  useEffect(() => {
    const opened = open();
    document.documentElement.lang = opened.locale;
    setDevice(opened);
  }, []);
  if (device === undefined) return null;

  const { locale, services, theme } = device;
  const changeTheme = (next: Theme) => {
    applyTheme(next);
    saveTheme(next);
    setDevice({ ...device, theme: next });
  };
  return (
    <I18nProvider locale={locale}>
      {services === undefined ? (
        <Closed />
      ) : (
        <Welcome services={services} theme={theme} onTheme={changeTheme} />
      )}
    </I18nProvider>
  );
}
