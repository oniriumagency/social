//! Pruebas de pertenencia (ADR-041): qué se acepta y, sobre todo, qué no.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::OnceLock;

use social_crypto::{
    CryptoError, MembershipIdentity, MembershipProof, SecretKey32, membership_root,
    verify_membership,
};

const SCOPE: &[u8] = b"social/v1/acct/0/epoch/115";
const SIGNAL: &[u8] = &[7; 32];

fn identity(n: u8) -> MembershipIdentity {
    MembershipIdentity::new(SecretKey32::from_bytes([n; 32]))
}

/// Veinte personas, como en un corte de verdad: en orden creciente.
fn members() -> &'static [[u8; 32]] {
    static MEMBERS: OnceLock<Vec<[u8; 32]>> = OnceLock::new();
    MEMBERS.get_or_init(|| {
        let mut all: Vec<_> = (1..=20).map(|n| identity(n).commitment()).collect();
        all.sort_unstable();
        all
    })
}

fn root() -> [u8; 32] {
    membership_root(members()).unwrap()
}

fn proof() -> &'static MembershipProof {
    static PROOF: OnceLock<MembershipProof> = OnceLock::new();
    PROOF.get_or_init(|| identity(3).prove(members(), SCOPE, SIGNAL).unwrap())
}

#[test]
fn accepts_a_member() {
    let p = proof();
    assert!(verify_membership(&root(), SCOPE, &p.code, SIGNAL, &p.proof));
    // Con el sobre de la lista cabe en el máximo de una entrada (1 MiB, en hex).
    assert!(p.proof.len() * 2 < 900_000, "{} bytes", p.proof.len());
}

#[test]
fn the_proof_serves_only_for_what_it_says() {
    let p = proof();
    let others = membership_root(&members()[1..]).unwrap();
    assert!(!verify_membership(
        &others, SCOPE, &p.code, SIGNAL, &p.proof
    ));
    let next = b"social/v1/acct/0/epoch/116";
    assert!(!verify_membership(&root(), next, &p.code, SIGNAL, &p.proof));
    let code = identity(4).code(SCOPE);
    assert!(!verify_membership(&root(), SCOPE, &code, SIGNAL, &p.proof));
    assert!(!verify_membership(
        &root(),
        SCOPE,
        &p.code,
        &[8; 32],
        &p.proof
    ));
}

#[test]
fn one_code_per_person_and_scope() {
    let p = proof();
    assert_eq!(p.code, identity(3).code(SCOPE));
    let again = identity(3).prove(members(), SCOPE, &[9; 32]).unwrap();
    assert_eq!(p.code, again.code);
    assert_ne!(p.code, identity(3).code(b"social/v1/acct/0/epoch/116"));
    assert_ne!(p.code, identity(4).code(SCOPE));
}

#[test]
fn rejects_an_outsider() {
    let result = identity(99).prove(members(), SCOPE, SIGNAL);
    assert_eq!(result.err(), Some(CryptoError::NotAMember));

    // Una lista propia da una prueba buena, pero contra otra raíz.
    let mut own = members().to_vec();
    own.push(identity(99).commitment());
    let p = identity(99).prove(&own, SCOPE, SIGNAL).unwrap();
    let own_root = membership_root(&own).unwrap();
    assert!(verify_membership(
        &own_root, SCOPE, &p.code, SIGNAL, &p.proof
    ));
    assert!(!verify_membership(
        &root(),
        SCOPE,
        &p.code,
        SIGNAL,
        &p.proof
    ));
}

#[test]
fn a_broken_proof_is_only_a_false_proof() {
    let p = proof();
    let check = |bytes: &[u8]| verify_membership(&root(), SCOPE, &p.code, SIGNAL, bytes);
    assert!(!check(&[]));
    assert!(!check(&[0xff; 64]));
    for len in [1, 100, p.proof.len() / 2, p.proof.len() - 1] {
        assert!(!check(&p.proof[..len]), "cortada en {len}");
    }
    // Un carácter hexadecimal cambiado en distintos sitios de la prueba.
    for part in 1..16 {
        let mut bytes = p.proof.clone();
        let at = bytes.len() * part / 16;
        bytes[at] = if bytes[at] == b'0' { b'1' } else { b'0' };
        assert!(!check(&bytes), "cambiada en {at}");
    }
}

#[test]
fn rejects_values_outside_the_field() {
    let p = proof();
    let zero = [0; 32];
    let big = [0xff; 32];
    for bad in [zero, big] {
        let list = [identity(1).commitment(), bad];
        assert_eq!(membership_root(&list), Err(CryptoError::InvalidCommitment));
        assert!(!verify_membership(&bad, SCOPE, &p.code, SIGNAL, &p.proof));
        assert!(!verify_membership(&root(), SCOPE, &bad, SIGNAL, &p.proof));
    }
}

/// Valores fijos: cambiar la biblioteca no puede cambiar en silencio quién es quién.
#[test]
fn known_values() {
    let id = identity(1);
    assert_eq!(
        hex::encode(id.commitment()),
        "0d8dd8d988feded7aaa7bf4e60c283dff6d78f8242cd19e7a5616a32508fa3b6"
    );
    assert_eq!(
        hex::encode(id.code(SCOPE)),
        "2d3d173af29d1d96ae50e03cc384461f5fedfda3d39d6b563ca7e01d68d3c782"
    );
    assert_eq!(
        hex::encode(root()),
        "1f2fe06852c4ec840c30af7a461eef37a8e2f0474c6969d880452b3180a7cb03"
    );
}
