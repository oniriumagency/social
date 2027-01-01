//! El secreto de cuenta: copia cifrada y eventos que firma la raíz (ADR-040).

#![allow(clippy::unwrap_used)]

use social_core::kinds::{DAY, KINDS};
use social_core::{AccountSecret, ErrorCode, Json, PhraseLanguage, UnsignedEvent};
use social_crypto::{SecretKey32, SigningKey};

const NOW: i64 = 1_800_000_000;

fn text(secret: &AccountSecret, language: PhraseLanguage) -> String {
    String::from_utf8(secret.phrase(language).unwrap().expose().to_vec()).unwrap()
}

#[test]
fn a_phrase_brings_the_account_back_even_if_typed_carelessly() {
    let secret = AccountSecret::generate().unwrap();
    for language in [PhraseLanguage::Spanish, PhraseLanguage::English] {
        let phrase = text(&secret, language);
        assert_eq!(phrase.split(' ').count(), 24);
        let careless: String = phrase
            .chars()
            .map(|c| match c {
                'á' => 'a',
                'é' => 'e',
                'í' => 'i',
                'ó' => 'o',
                'ú' | 'ü' => 'u',
                'ñ' => 'n',
                other => other,
            })
            .collect::<String>()
            .to_uppercase()
            .replace(' ', " \n ");
        for typed in [&phrase, &careless] {
            let back = AccountSecret::from_phrase(typed).unwrap();
            assert_eq!(back.account(), secret.account());
            assert!(secret.matches_phrase(typed));
        }
    }
    let other = AccountSecret::generate().unwrap();
    assert!(!secret.matches_phrase(&text(&other, PhraseLanguage::Spanish)));
}

#[test]
fn the_sealed_copy_opens_only_with_its_lock_and_account() {
    let secret = AccountSecret::generate().unwrap();
    let account = secret.account().unwrap();
    let lock = SecretKey32::generate().unwrap();
    let sealed = secret.seal(&lock).unwrap();
    let back = AccountSecret::open(&lock, &sealed, &account).unwrap();
    assert_eq!(back.account(), Ok(account));

    let fails = |lock: &SecretKey32, sealed: &[u8], account: &[u8; 32]| {
        let err = AccountSecret::open(lock, sealed, account).err().unwrap();
        assert_eq!(err.to_string(), "E_CRYPTO_AEAD");
    };
    fails(&SecretKey32::generate().unwrap(), &sealed, &account);
    fails(&lock, &sealed, &[7; 32]);
    let mut broken = sealed;
    *broken.last_mut().unwrap() ^= 1;
    fails(&lock, &broken, &account);
}

#[test]
fn the_root_authorizes_a_device_for_everything_a_device_may_sign() {
    let secret = AccountSecret::generate().unwrap();
    let device = SigningKey::generate().unwrap().verifying_key().to_bytes();
    let grant = secret
        .grant_device(&device, NOW, NOW + 90 * DAY, "Chrome")
        .unwrap();
    assert_eq!(grant.account(), &secret.account().unwrap());
    assert_eq!(grant.signer(), grant.account());
    let caps = grant.unsigned().content["caps"].as_array().unwrap();
    for spec in KINDS {
        assert_eq!(
            caps.contains(&Json::from(spec.kind)),
            spec.signer.delegable(),
            "{}",
            spec.kind
        );
    }
    let too_long = secret.grant_device(&device, NOW, NOW + 90 * DAY + 1, "Chrome");
    assert_eq!(
        too_long.err().unwrap().to_string().split(':').next(),
        Some("E_LIMIT_EXCEEDED")
    );
    assert_eq!(
        secret.revoke_device(&device, NOW).unwrap().unsigned().kind,
        "device.revoke"
    );
    let dismiss = secret.dismiss_reports(&device, NOW).unwrap();
    assert_eq!(dismiss.unsigned().kind, "auth.request");
    let action = |action| secret.moderate(&device, action, "spam", NOW);
    assert_eq!(action("restore").unwrap().unsigned().kind, "mod.action");
    assert!(
        action("erase")
            .unwrap_err()
            .to_string()
            .starts_with("E_SCHEMA")
    );
}

#[test]
fn a_draft_is_signed_outside_only_if_it_is_valid() {
    let device = SigningKey::generate().unwrap();
    let signer = device.verifying_key().to_bytes();
    let account = AccountSecret::generate().unwrap().account().unwrap();
    let draft = |extra: &str, content: &str| {
        format!(
            r#"{{{extra}"account":"{}","created_at":{NOW},"kind":"follow.set","tags":[],"content":{content}}}"#,
            social_core::encode_key(&account)
        )
    };
    let good = format!(
        r#"{{"target_account":"{}","value":true}}"#,
        social_core::encode_key(&signer)
    );
    let unsigned = UnsignedEvent::from_draft(&draft("", &good), &signer).unwrap();
    let sig = device.sign(&unsigned.id()).to_bytes();
    let event = unsigned.clone().with_signature(sig).unwrap();
    assert_eq!(event.signer(), &signer);
    let bad = unsigned.with_signature([1; 64]).err().unwrap();
    assert_eq!(bad.code, ErrorCode::SigInvalid);

    let reject = |text: &str| UnsignedEvent::from_draft(text, &signer).err().unwrap().code;
    assert_eq!(reject(&draft("", "{}")), ErrorCode::Schema);
    assert_eq!(
        reject(&draft(r#""signer":"x","#, &good)),
        ErrorCode::UnknownField
    );
    assert_eq!(reject("[]"), ErrorCode::Schema);
}
