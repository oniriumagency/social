//! Sistema de pruebas de la lista (`docs/06` §11.3, ADR-030 y ADR-041).

use std::sync::Arc;

use social_core::list::{PROOF_SYSTEM_1, ProofStatement};
use social_crypto::{membership_root, verify_membership};

/// Comprueba pruebas de pertenencia y calcula raíces, siempre a través de `social-crypto`.
pub trait ProofSystem: Send + Sync {
    /// Raíz del árbol de estos compromisos, en su orden. `None` si alguno no es válido o no
    /// hay sistema de pruebas.
    fn root(&self, commitments: &[[u8; 32]]) -> Option<[u8; 32]>;
    /// La prueba demuestra `statement` contra `root`.
    fn verify(&self, statement: &ProofStatement, root: &[u8; 32], proof: &[u8]) -> bool;
    /// Hay sistema de pruebas. Si no, la lista no acepta ninguna entrada.
    fn available(&self) -> bool;
}

/// El sistema de pruebas de la lista.
#[derive(Debug, Clone, Copy, Default)]
pub struct Membership;

impl ProofSystem for Membership {
    fn root(&self, commitments: &[[u8; 32]]) -> Option<[u8; 32]> {
        membership_root(commitments).ok()
    }
    fn verify(&self, statement: &ProofStatement, root: &[u8; 32], proof: &[u8]) -> bool {
        statement.proof_system == PROOF_SYSTEM_1
            && verify_membership(
                root,
                statement.scope.as_bytes(),
                &statement.code,
                &statement.signal,
                proof,
            )
    }
    fn available(&self) -> bool {
        true
    }
}

/// Sin sistema de pruebas: la lista rechaza toda entrada (`docs/06` §11.3).
#[derive(Debug, Clone, Copy, Default)]
pub struct NoProofs;

impl ProofSystem for NoProofs {
    fn root(&self, _: &[[u8; 32]]) -> Option<[u8; 32]> {
        None
    }
    fn verify(&self, _: &ProofStatement, _: &[u8; 32], _: &[u8]) -> bool {
        false
    }
    fn available(&self) -> bool {
        false
    }
}

/// [`ProofSystem::root`] en un hilo aparte: con muchos compromisos tarda cerca de un segundo.
pub(crate) async fn root(
    proofs: &Arc<dyn ProofSystem>,
    commitments: &[[u8; 32]],
) -> Option<[u8; 32]> {
    let (proofs, commitments) = (Arc::clone(proofs), commitments.to_vec());
    tokio::task::spawn_blocking(move || proofs.root(&commitments))
        .await
        .ok()
        .flatten()
}

/// [`ProofSystem::verify`] en un hilo aparte.
pub(crate) async fn verify(
    proofs: &Arc<dyn ProofSystem>,
    statement: ProofStatement,
    root: [u8; 32],
    proof: &[u8],
) -> bool {
    let (proofs, proof) = (Arc::clone(proofs), proof.to_vec());
    tokio::task::spawn_blocking(move || proofs.verify(&statement, &root, &proof))
        .await
        .unwrap_or(false)
}
