//! Los comprobantes con los que la app decide por su cuenta quién firma y con qué nivel.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use social_core::kinds::DAY;
use social_core::list::{LEVEL_VALIDITY, MARK};
use social_core::vectors_list::{MemoryListContext, test_listing, vector_context};
use social_core::{
    AccountSecret, ErrorCode, Evidence, Json, PhraseLanguage, UnsignedEvent, without_proof,
};
use social_crypto::{SecretKey32, SigningKey};

/// Una hora fija.
const T: i64 = 82_871 * MARK;

struct Person {
    secret: AccountSecret,
    device: SigningKey,
}

impl Person {
    fn new() -> Self {
        Self {
            secret: AccountSecret::generate().unwrap(),
            device: SigningKey::from_seed(&SecretKey32::generate().unwrap()),
        }
    }

    fn grant(&self, at: i64, until: i64) -> Vec<u8> {
        let device = self.device.verifying_key().to_bytes();
        let grant = self.secret.grant_device(&device, at, until, "prueba");
        grant.unwrap().to_canonical_vec()
    }

    fn listing(&self, level: i64) -> Vec<u8> {
        test_listing(&self.secret, level, T).unwrap()
    }

    fn sign(&self, kind: &str, at: i64, content: &str) -> Vec<u8> {
        let Json::Object(content) = Json::parse(content.as_bytes()).unwrap() else {
            panic!("contenido");
        };
        UnsignedEvent {
            account: self.secret.account().unwrap(),
            signer: self.device.verifying_key().to_bytes(),
            created_at: at,
            kind: kind.to_owned(),
            tags: vec![],
            content,
        }
        .sign(&self.device)
        .unwrap()
        .to_canonical_vec()
    }

    fn post(&self, at: i64) -> Vec<u8> {
        let zone = r#"{"id":"z_3k9dq7m2x4pa","mode":"home"}"#;
        self.sign(
            "post.create",
            at,
            &format!(r#"{{"lang":"es","text":"hola","zone":{zone}}}"#),
        )
    }
}

fn evidence(grants: &[Vec<u8>], entries: &[Vec<u8>]) -> Evidence {
    let mut evidence = Evidence::default();
    for grant in grants {
        evidence.add_grant(grant).unwrap();
    }
    for entry in entries {
        evidence.add_entry(entry, &vector_context()).unwrap();
    }
    evidence
}

#[test]
fn with_both_proofs_the_event_is_valid_and_has_its_level() {
    let ana = Person::new();
    let evidence = evidence(&[ana.grant(T, T + 90 * DAY)], &[ana.listing(2)]);
    assert_eq!(evidence.check(&ana.post(T)), Ok(Some(2)));
    // El nivel 2 dura 10 días sin renovar.
    let later = ana.post(T + LEVEL_VALIDITY);
    assert_eq!(evidence.check(&later), Ok(Some(1)));
}

#[test]
fn what_the_proofs_do_not_cover_is_rejected() {
    let (ana, beto) = (Person::new(), Person::new());
    let (grant, listing) = (ana.grant(T, T + DAY), ana.listing(2));
    let refused = |evidence: &Evidence, event: &[u8]| evidence.check(event).unwrap_err().code;
    let post = ana.post(T + 1);

    let good = evidence(std::slice::from_ref(&grant), std::slice::from_ref(&listing));
    assert_eq!(
        refused(&good, &ana.post(T - 1)),
        ErrorCode::DelegationExpired
    );
    assert_eq!(
        refused(&good, &ana.post(T + DAY)),
        ErrorCode::DelegationExpired
    );
    assert_eq!(refused(&good, &beto.post(T)), ErrorCode::DelegationMissing);

    // El permiso y el nivel son de otra persona.
    let foreign = evidence(&[beto.grant(T, T + DAY)], &[beto.listing(3)]);
    assert_eq!(refused(&foreign, &post), ErrorCode::DelegationMissing);
    let mixed = evidence(std::slice::from_ref(&grant), &[beto.listing(3)]);
    assert_eq!(refused(&mixed, &post), ErrorCode::AttestationMissing);

    // Con nivel 1 no se publican imágenes.
    let low = evidence(&[grant], &[ana.listing(1)]);
    assert_eq!(low.check(&post), Ok(Some(1)));
    let avatar = format!(
        r#"{{"avatar":"{}","name":"Ana"}}"#,
        social_core::vectors::CID
    );
    let profile = ana.sign("account.profile", T + 1, &avatar);
    assert_eq!(refused(&low, &profile), ErrorCode::LevelInsufficient);
}

#[test]
fn only_the_account_gives_permissions() {
    let (ana, thief) = (Person::new(), Person::new());
    let mut evidence = Evidence::default();
    // Un dispositivo no puede darse permiso a sí mismo.
    let Json::Object(grant) = Json::parse(&ana.grant(T, T + DAY)).unwrap() else {
        panic!("evento");
    };
    let forged = UnsignedEvent {
        account: ana.secret.account().unwrap(),
        signer: thief.device.verifying_key().to_bytes(),
        created_at: T,
        kind: "device.grant".to_owned(),
        tags: vec![],
        content: grant["content"].as_object().unwrap().clone(),
    }
    .sign(&thief.device)
    .unwrap();
    assert!(evidence.add_grant(&forged.to_canonical_vec()).is_err());
    assert!(evidence.add_grant(&ana.post(T)).is_err());
    let revoke = ana.secret.revoke_device(&[7; 32], T).unwrap();
    assert!(evidence.add_grant(&revoke.to_canonical_vec()).is_err());
}

#[test]
fn only_the_witnesses_give_levels() {
    let ana = Person::new();
    let listing = String::from_utf8(ana.listing(2)).unwrap();
    let mut evidence = Evidence::default();
    let mut refused = |entry: &str, ctx: &MemoryListContext| {
        evidence.add_entry(entry.as_bytes(), ctx).unwrap_err().code
    };
    let ctx = vector_context();
    let raised = listing.replace("\"level\":2", "\"level\":3");
    assert_eq!(refused(&raised, &ctx), ErrorCode::IdMismatch);

    let Json::Object(mut entry) = Json::parse(listing.as_bytes()).unwrap() else {
        panic!("entrada");
    };
    entry.remove("confirmation");
    let alone = Json::Object(entry).to_canonical_string();
    assert_eq!(refused(&alone, &ctx), ErrorCode::WitnessQuorum);

    // La app conoce a otro testigo.
    let other = MemoryListContext {
        witness_sets: [(1, vec![ana.device.verifying_key().to_bytes()])].into(),
        ..MemoryListContext::default()
    };
    assert!(evidence.add_entry(listing.as_bytes(), &other).is_err());
    assert_eq!(evidence.level(&ana.secret.account().unwrap(), T), None);
}

#[test]
fn an_entry_is_worth_the_same_without_its_proof() {
    let ana = Person::new();
    let listing = String::from_utf8(ana.listing(2)).unwrap();
    let heavy = listing.replacen("\"sigs\"", "\"proof\":\"00ff\",\"sigs\"", 1);
    assert_ne!(heavy, listing);
    assert_eq!(without_proof(heavy.as_bytes()).unwrap(), listing.as_bytes());
    assert!(without_proof(b"[]").is_err());
}

#[test]
fn a_phrase_is_enough_to_make_a_test_account() {
    let ana = Person::new();
    let phrase = ana.secret.phrase(PhraseLanguage::Spanish).unwrap();
    let same = AccountSecret::from_phrase(std::str::from_utf8(phrase.expose()).unwrap()).unwrap();
    assert_eq!(test_listing(&same, 2, T).unwrap(), ana.listing(2));
}
