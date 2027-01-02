"use client";

import {
  browserHidden,
  browserHomeZone,
  createGatewayClient,
  createInvitations,
  createKeyring,
  createListMembership,
  createZoneFinder,
} from "@social/app";
import { Home, type HomeServices } from "@social/app/home";
import { Closed, Welcome, type WelcomeServices } from "@social/app/welcome";
import { pickLocale, type Locale } from "@social/i18n";
import { applyTheme, I18nProvider, loadTheme, saveTheme, type Theme } from "@social/ui";
import { useEffect, useState } from "react";

import { network } from "./network.ts";

interface Device {
  locale: Locale;
  theme: Theme;
  /** Falta si esta versión no está conectada a ninguna red. */
  services: (WelcomeServices & HomeServices) | undefined;
}

/** Lo que solo se sabe en el navegador. */
function open(): Device {
  const { hostname, origin } = window.location;
  const keys = network(hostname);
  const gateway = createGatewayClient({ baseUrl: origin, witnesses: keys?.witnesses ?? [] });
  return {
    locale: pickLocale(navigator.languages),
    theme: loadTheme(),
    services: keys && {
      keyring: createKeyring(),
      invitations: createInvitations({ ...keys, baseUrl: origin }),
      membership: createListMembership({ ...keys, baseUrl: origin }),
      gateway,
      // El catálogo lo sirve la propia web.
      zones: createZoneFinder({ baseUrl: origin, crowded: (signal) => gateway.openZones(signal) }),
      homeZone: browserHomeZone(),
      hidden: browserHidden(),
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
        <Welcome
          services={services}
          theme={theme}
          onTheme={changeTheme}
          home={(ready) => (
            <Home services={services} theme={theme} onTheme={changeTheme} {...ready} />
          )}
        />
      )}
    </I18nProvider>
  );
}
