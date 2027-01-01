/**
 * @social/app: lo que comparten la web y el escritorio. De momento, el cliente de la
 * pasarela, la caché de lo consultado, las llaves de este navegador, el alta en la lista, las
 * invitaciones, la zona de la persona, las imágenes y publicar.
 */

export { createGatewayClient } from "./client.ts";
export type {
  AccountInfo,
  FeedOptions,
  FeedPage,
  GatewayClient,
  GatewayOptions,
  Info,
  InForce,
  Mine,
  ModerationPage,
  PostInfo,
  Published,
  Reported,
  ReportQueue,
  Surroundings,
  ThreadPage,
  TimelinePage,
} from "./client.ts";
export { GatewayError, ImageError, KeyringError } from "./errors.ts";
export type { GatewayCode, ImageCode, KeyringCode } from "./errors.ts";
export type { SignedEvent } from "./events.ts";
export { prepareAvatar, prepareImage } from "./images.ts";
export type { PreparedImage } from "./images.ts";
export { readPost } from "./posts.ts";
export type { FeedPost } from "./posts.ts";
export { readProfile } from "./profiles.ts";
export type { Profile } from "./profiles.ts";
export { createPublisher } from "./publish.ts";
export type { PostDraft, ProfileDraft, Publisher, PublisherOptions, Report } from "./publish.ts";
export { createModerator } from "./moderator.ts";
export type { ModDraft, Moderator, ModeratorOptions } from "./moderator.ts";
export { readModAction } from "./mod-actions.ts";
export type { ModAction, ModActionKind, ReportReason } from "./mod-actions.ts";
export { createKeyring } from "./keyring.ts";
export type {
  Keyring,
  KeyringOptions,
  KeyringStatus,
  PendingAccount,
  SetupOptions,
} from "./keyring.ts";
export { browserKeyStore } from "./keystore.ts";
export type { Enrollment, KeyStore, SentInvite, StoredKeys } from "./keystore.ts";
export { createInvitations } from "./invitations.ts";
export type {
  Invitation,
  InvitationOptions,
  Invitations,
  InviteDraft,
  OpenedInvite,
} from "./invitations.ts";
export { createListMembership } from "./list.ts";
export type { FinishOptions, ListMembership, ListStatus, Preparation } from "./list.ts";
export type { NodeOptions } from "./node.ts";
export { createQueryClient, eventQuery, infoQuery } from "./queries.ts";
export { readDevices } from "./devices.ts";
export type { Device } from "./devices.ts";
export { browserHidden } from "./hidden.ts";
export type { HiddenAccount, HiddenStore } from "./hidden.ts";
export { browserHomeZone } from "./home-zone.ts";
export type { HomeZone, HomeZoneStore } from "./home-zone.ts";
export { createZoneFinder } from "./zones.ts";
export type { FindOptions, ZoneFinder, ZoneFinderOptions } from "./zones.ts";
