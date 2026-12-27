//! El paquete de una invitación: qué abre, qué rechaza y qué no deja ver.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use proptest::prelude::*;
use social_core::list::INVITE_VALIDITY;
use social_core::{Invite, InviteCode, PARCEL_LEN, offer_from_root};
use social_crypto::{SecretKey32, SigningKey};

const NOW: i64 = 1_790_000_000;

fn root() -> SigningKey {
    SigningKey::from_seed(&SecretKey32::from_bytes([9; 32]))
}

#[test]
fn only_its_code_opens_a_parcel() {
    let offer = offer_from_root(&root(), NOW, Some([7; 32])).unwrap();
    assert_eq!(offer.parcel.len(), PARCEL_LEN);
    let text = String::from_utf8(offer.code.to_text().expose().to_vec()).unwrap();
    let typed = InviteCode::from_text(&text.to_lowercase()).unwrap();
    let invite = Invite::open(&typed, &offer.parcel).unwrap();
    assert_eq!(invite.expires_at, NOW + INVITE_VALIDITY);
    assert_eq!(invite.from, Some([7; 32]));

    let error = |code: &InviteCode, parcel: &[u8]| {
        let error = Invite::open(code, parcel).unwrap_err().to_string();
        error.split(':').next().unwrap().to_owned()
    };
    let other = InviteCode::generate().unwrap();
    assert_eq!(error(&other, &offer.parcel), "E_CRYPTO_AEAD");
    let mut damaged = offer.parcel.clone();
    damaged[PARCEL_LEN / 2] ^= 1;
    assert_eq!(error(&offer.code, &damaged), "E_CRYPTO_AEAD");
    assert_eq!(error(&offer.code, &[]), "E_CRYPTO_LENGTH");
}

proptest! {
    /// Un carácter mal copiado, o dos vecinos cambiados de sitio, se notan.
    #[test]
    fn a_typo_is_noticed(at in 0usize..32, digit in 0usize..32) {
        const ALPHABET: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
        let code = InviteCode::generate().unwrap();
        let good: Vec<u8> = code.to_text().expose().iter().copied().filter(|b| *b != b'-').collect();
        let read = |text: &[u8]| InviteCode::from_text(std::str::from_utf8(text).unwrap());
        prop_assert!(read(&good).unwrap().box_id() == code.box_id());
        let mut typo = good.clone();
        typo[at] = ALPHABET[digit];
        prop_assert_eq!(read(&typo).is_ok(), typo == good);
        let mut swapped = good.clone();
        swapped.swap(at, (at + 1) % 32);
        prop_assert_eq!(read(&swapped).is_ok(), swapped == good);
    }
}
