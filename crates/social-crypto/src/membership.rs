//! Pruebas de pertenencia anónimas (ADR-030, ADR-041).
//!
//! Quien tiene un secreto de identidad demuestra que su compromiso está en una lista pública,
//! sin decir cuál es, y publica un código que depende solo de su identidad y del ámbito: dos
//! pruebas de la misma persona para el mismo ámbito dan el mismo código.
//!
//! El circuito y las pruebas son de `semaphore-rs` con ProveKit (`proof_system` 1). Aquí solo
//! se traducen tipos: nada de esto es una construcción propia (I-8).

use std::panic::{AssertUnwindSafe, catch_unwind};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use semaphore_rs::identity::Identity;
use semaphore_rs::protocol::generate_nullifier_hash;
use semaphore_rs::provekit::{self, Proof, TREE_DEPTH};
use semaphore_rs::{Field, MODULUS, hash_to_field};
use semaphore_rs_poseidon::Poseidon;
use semaphore_rs_trees::cascading::CascadingMerkleTree;
use zeroize::Zeroizing;

use crate::{CryptoError, SecretKey32};

/// Secreto de identidad. No sale del dispositivo (I-3).
///
/// Se borra al liberarse. Crear una prueba deja copias temporales en la memoria de la
/// biblioteca, que no las borra.
pub struct MembershipIdentity(SecretKey32);

/// Una prueba y el código que publica.
pub struct MembershipProof {
    /// Código de esta identidad en el ámbito.
    pub code: [u8; 32],
    /// Bytes de la prueba. La misma prueba se puede escribir de varias formas: no sirven
    /// como identificador.
    pub proof: Vec<u8>,
}

impl MembershipIdentity {
    /// Toma el secreto de la identidad.
    #[must_use]
    pub const fn new(secret: SecretKey32) -> Self {
        Self(secret)
    }

    /// Compromiso público de esta identidad. No revela el secreto.
    #[must_use]
    pub fn commitment(&self) -> [u8; 32] {
        self.identity().commitment().to_be_bytes()
    }

    /// Código de esta identidad en `scope`.
    #[must_use]
    pub fn code(&self, scope: &[u8]) -> [u8; 32] {
        generate_nullifier_hash(&self.identity(), hash_to_field(scope)).to_be_bytes()
    }

    /// Demuestra que el compromiso de esta identidad está en `commitments`, para `scope`, y
    /// liga la prueba a `signal`.
    ///
    /// # Errors
    /// [`CryptoError::NotAMember`] si no está, [`CryptoError::InvalidCommitment`] si alguno
    /// no es válido, o [`CryptoError::ProofFailure`].
    pub fn prove(
        &self,
        commitments: &[[u8; 32]],
        scope: &[u8],
        signal: &[u8],
    ) -> Result<MembershipProof, CryptoError> {
        let own = self.commitment();
        let index = commitments
            .iter()
            .position(|c| *c == own)
            .ok_or(CryptoError::NotAMember)?;
        let path = tree(commitments)?.proof(index);
        let proof = provekit::generate_proof(
            &self.identity(),
            &path,
            hash_to_field(scope),
            hash_to_field(signal),
        )
        .map_err(|_| CryptoError::ProofFailure)?;
        Ok(MembershipProof {
            code: self.code(scope),
            proof: to_bytes(&proof)?,
        })
    }

    fn identity(&self) -> Identity {
        let mut secret = Zeroizing::new(*self.0.expose());
        Identity::from_secret(secret.as_mut(), None)
    }
}

/// Raíz del árbol de `commitments`, en su orden. Las hojas que sobran valen cero.
///
/// # Errors
/// [`CryptoError::InvalidCommitment`] si alguno es cero o no es menor que el orden del campo.
pub fn membership_root(commitments: &[[u8; 32]]) -> Result<[u8; 32], CryptoError> {
    Ok(tree(commitments)?.root().to_be_bytes())
}

/// Comprueba que `proof` demuestra que alguien de la lista con raíz `root` publicó `code`
/// para `scope` y lo ligó a `signal`. Una prueba mal escrita es solo una prueba falsa.
#[must_use]
pub fn verify_membership(
    root: &[u8; 32],
    scope: &[u8],
    code: &[u8; 32],
    signal: &[u8],
    proof: &[u8],
) -> bool {
    let (Some(root), Some(code)) = (element(root), element(code)) else {
        return false;
    };
    // La prueba llega de la red: si la biblioteca entrara en pánico con una mal hecha, no
    // debe llevarse por delante al nodo. En la web un pánico aborta el módulo y esto no lo
    // recoge, y en ningún sitio recoge la falta de memoria ni el desbordamiento de pila.
    catch_unwind(AssertUnwindSafe(|| {
        from_bytes(proof).is_some_and(|proof| {
            provekit::verify_proof(
                root,
                code,
                hash_to_field(signal),
                hash_to_field(scope),
                &proof,
            )
            .unwrap_or(false)
        })
    }))
    .unwrap_or(false)
}

fn tree(commitments: &[[u8; 32]]) -> Result<CascadingMerkleTree<Poseidon>, CryptoError> {
    if commitments.len() > 1 << TREE_DEPTH {
        return Err(CryptoError::InvalidCommitment);
    }
    let leaves = commitments
        .iter()
        .map(|c| element(c).ok_or(CryptoError::InvalidCommitment))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(CascadingMerkleTree::new_with_leaves(
        Vec::new(),
        TREE_DEPTH,
        &Field::ZERO,
        &leaves,
    ))
}

/// Elemento del campo distinto de cero, en big-endian (`docs/06` §11.1).
fn element(bytes: &[u8; 32]) -> Option<Field> {
    let value = Field::from_be_bytes(*bytes);
    (value != Field::ZERO && value < MODULUS).then_some(value)
}

/// La biblioteca escribe la prueba como texto base64url; en la lista viajan sus bytes.
fn to_bytes(proof: &Proof) -> Result<Vec<u8>, CryptoError> {
    match serde_json::to_value(proof) {
        Ok(serde_json::Value::String(text)) => URL_SAFE_NO_PAD
            .decode(text)
            .map_err(|_| CryptoError::ProofFailure),
        _ => Err(CryptoError::ProofFailure),
    }
}

fn from_bytes(bytes: &[u8]) -> Option<Proof> {
    serde_json::from_value(serde_json::Value::String(URL_SAFE_NO_PAD.encode(bytes))).ok()
}
