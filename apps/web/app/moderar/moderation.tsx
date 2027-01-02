"use client";

import { browserKeyStore, createGatewayClient, createKeyring } from "@social/app";
import { Moderation, type ModerationServices } from "@social/app/moderation";
import { Closed } from "@social/app/welcome";
import { pickLocale, type Locale } from "@social/i18n";
import { I18nProvider } from "@social/ui";
import { useEffect, useState } from "react";

import { network } from "../network.ts";

interface Device {
  locale: Locale;
  /** Falta si esta versión no está conectada a ninguna red. */
  services: ModerationServices | undefined;
}

/** Lo que solo se sabe en el navegador. */
function open(): Device {
  const { hostname, origin } = window.location;
  const keys = network(hostname);
  return {
    locale: pickLocale(navigator.languages),
    services: keys && {
      gateway: createGatewayClient({ baseUrl: origin, witnesses: keys.witnesses }),
      // Aparte de la cuenta personal que pueda haber en este navegador (ADR-060).
      keyring: createKeyring({ store: browserKeyStore("social-moderation") }),
    },
  };
}

export function ModerationApp() {
  const [device, setDevice] = useState<Device>();
  useEffect(() => {
    const opened = open();
    document.documentElement.lang = opened.locale;
    setDevice(opened);
  }, []);
  if (device === undefined) return null;
  return (
    <I18nProvider locale={device.locale}>
      {device.services === undefined ? <Closed /> : <Moderation services={device.services} />}
    </I18nProvider>
  );
}
