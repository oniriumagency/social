//! Hueco del sistema de pruebas de ADR-030, que llega con F1-T29.

use social_core::list::ProofStatement;

/// Comprueba pruebas de pertenencia y calcula raíces, siempre a través de `social-crypto`.
pub trait ProofSystem: Send + Sync {
    /// Raíz del árbol de estos compromisos, en su orden. `None` si no hay sistema de pruebas.
    fn root(&self, commitments: &[[u8; 32]]) -> Option<[u8; 32]>;
    /// La prueba demuestra `statement` contra `root`.
    fn verify(&self, statement: &ProofStatement, root: &[u8; 32], proof: &[u8]) -> bool;
    /// Hay sistema de pruebas. Si no, la lista no acepta ninguna entrada.
    fn available(&self) -> bool;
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
