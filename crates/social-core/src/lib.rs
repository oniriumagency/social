//! # social-core
//!
//! Implementación de referencia del protocolo de Social (`docs/06`, ADR-007): el valor
//! JSON estricto del protocolo, la canonicalización JCS (RFC 8785), la envoltura de
//! evento, su identificador, su firma y su verificación.
//!
//! La misma biblioteca se compila a nativo (servicios, nodo, escritorio) y a WASM (web),
//! para que todos los participantes validen exactamente igual. Toda la criptografía pasa
//! por `social-crypto` (I-8).

#![forbid(unsafe_code)]

mod account;
mod error;
mod event;
mod evidence;
mod hexfmt;
mod invite;
#[cfg(feature = "membership")]
mod join;
pub mod json;
pub mod kinds;
pub mod list;
pub mod schema;
mod validate;
pub mod vectors;
pub mod vectors_account;
pub mod vectors_ids;
pub mod vectors_invite;
pub mod vectors_list;
#[cfg(feature = "membership")]
pub mod vectors_membership;
mod vectors_validation;

pub use account::{AccountError, AccountSecret, PhraseLanguage};
pub use error::{CoreError, ErrorCode};
pub use event::{
    ENVELOPE_FIELDS, Event, MAX_EVENT_BYTES, MAX_TAGS, PROTOCOL_VERSION, Tag, UnsignedEvent,
};
pub use evidence::{Evidence, without_proof};
pub use hexfmt::{decode_key, encode_key};
pub use invite::{Invite, InviteCode, Offer, PARCEL_LEN, offer_from_root};
#[cfg(feature = "membership")]
pub use join::{
    account_wait, check_confirmed_account, check_confirmed_enrollment, check_offered_cut,
};
pub use json::Json;
pub use validate::{
    Attestation, DeviceGrant, MIN_LEVEL_MEDIA, ValidationContext, validate_event, validate_parsed,
};
