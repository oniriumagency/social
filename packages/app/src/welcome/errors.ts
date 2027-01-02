import type { MessageKey } from "@social/i18n";

/** Qué se le dice a la persona según el código. Lo que no está aquí enseña el código. */
const MESSAGES: Readonly<Record<string, MessageKey>> = {
  E_NETWORK: "error.network",
  E_TIMEOUT: "error.network",
  E_WITNESSES_UNAVAILABLE: "error.network",
  E_NODE_BEHIND: "error.network",
  E_RESPONSE_INVALID: "error.untrusted",
  E_WITNESS_QUORUM: "error.untrusted",
  E_WITNESS_SET_UNKNOWN: "error.untrusted",
  E_CUT_GROUP: "error.untrusted",
  E_CUT_CONTINUITY: "error.untrusted",
  E_CUT_STALE: "error.clock",
  E_ENTRY_WINDOW: "error.clock",
  E_CLOCK_SKEW: "error.clock",
  E_INVITE_CODE: "error.code",
  E_CODE_USED: "error.codeUsed",
  E_CRYPTO_PHRASE_WORD: "error.phrase",
  E_CRYPTO_PHRASE_LENGTH: "error.phrase",
  E_CRYPTO_PHRASE_CHECKSUM: "error.phrase",
  E_KEYS_OTHER_ACCOUNT: "error.otherAccount",
  E_CRYPTO_PASSKEY_UNSUPPORTED: "error.passkeyUnsupported",
  E_CRYPTO_PASSKEY_DENIED: "error.passkeyDenied",
  E_CRYPTO_WEB_KEY_UNSUPPORTED: "error.browser",
  E_KEYS_STORAGE: "error.storage",
  E_KEYS_EXIST: "error.exists",
  E_LIST_EMPTY: "error.fewPeople",
  E_CUT_TOO_SMALL: "error.fewPeople",
  E_CRYPTO_NOT_A_MEMBER: "error.notMember",
  E_ZONES_LOCATION_DENIED: "error.locationDenied",
  E_ZONES_LOCATION_UNAVAILABLE: "error.locationUnavailable",
  E_ZONES_LOCATION_UNCERTAIN: "error.locationUncertain",
  E_ZONES_FILE: "error.map",
  E_ZONE_UNKNOWN: "error.map",
  E_ZONE_CHANGE_LIMIT: "error.zoneChange",
  E_IMAGE_UNREADABLE: "error.photoUnreadable",
  E_IMAGE_CANVAS_BLOCKED: "error.photoBlocked",
  E_MEDIA_BUSY: "error.busy",
  E_MEDIA_UNAVAILABLE: "error.photosOff",
  E_LEVEL_UNAVAILABLE: "error.busy",
  E_LEVEL_INSUFFICIENT: "error.level",
  E_ATTESTATION_MISSING: "error.level",
  E_DELEGATION_REVOKED: "error.device",
  E_DELEGATION_EXPIRED: "error.device",
  E_LIMIT_EXCEEDED: "error.tooLong",
  E_ACCOUNT_SUSPENDED: "error.suspended",
  E_MEDIA_BLOCKED: "error.photoModerated",
  E_FOLLOW_LIMIT: "error.followLimit",
  E_RATE_LIMITED: "error.tooMany",
  E_TARGET_UNKNOWN: "error.gone",
  E_NOT_FOUND: "error.gone",
};

export const messageFor = (code: string): MessageKey => MESSAGES[code] ?? "error.unknown";

/** El código estable de un fallo. Nunca su mensaje: podría llevar datos. */
export function codeOf(err: unknown): string {
  const code = typeof err === "object" && err !== null && "code" in err ? err.code : undefined;
  return typeof code === "string" && /^E_[A-Z0-9_]{1,62}$/.test(code) ? code : "E_UNEXPECTED";
}
