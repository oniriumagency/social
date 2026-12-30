import type { HomeZoneStore } from "../home-zone.ts";
import type { Invitations } from "../invitations.ts";
import type { Keyring } from "../keyring.ts";
import type { ListMembership } from "../list.ts";
import type { ZoneFinder } from "../zones.ts";

/** Lo que usa la bienvenida. La web y el escritorio lo montan cada uno a su manera. */
export interface WelcomeServices {
  keyring: Keyring;
  invitations: Invitations;
  membership: ListMembership;
  zones: ZoneFinder;
  homeZone: HomeZoneStore;
}

/** Nombre público del dispositivo. Es el mismo para todos: no dice nada de nadie. */
export const DEVICE_LABEL = "Web";
