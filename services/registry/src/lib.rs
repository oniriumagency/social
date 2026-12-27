//! Lista pública de verificación (`docs/06` §11, ADR-030, ADR-033 y ADR-034; F1-T28).
//!
//! Cada nodo guarda su copia en una base de datos propia (I-5). Este crate es el
//! administrador: comprueba, firma como testigo si le toca, y guarda. No abre conexiones de
//! red: [`node`] habla con los demás a través del portero.
//!
//! - [`Registry::submit`]: una entrada nueva llega a un testigo, que la comprueba y la firma.
//! - [`Registry::import`]: una entrada ya confirmada llega de otro nodo.
//! - [`Registry::apply_witness_set`]: cambio de testigos, normal o de emergencia.
//! - [`Registry::summary`], [`Registry::stage`] y [`Registry::settle`]: ponerse al día.
//! - [`Registry::level`]: nivel de una cuenta en un instante. [`serve_levels`] se lo da a
//!   la pasarela.
//!
//! Además guarda por unos días las invitaciones cifradas ([`Registry::keep_parcel`]), que no
//! son parte de la lista.
//!
//! [`Membership`] comprueba las pruebas anónimas. Con [`NoProofs`] se rechaza todo.

pub mod app;
mod entrance;
mod error;
mod levels;
pub mod node;
mod parcels;
mod private;
mod proofs;
mod registry;
mod rules;
mod store;
mod sync;

pub use entrance::{CurrentNode, serve_entrance};
pub use error::{RegistryError, RuleCode};
pub use levels::serve_levels;
pub use parcels::Kept;
pub use proofs::{Membership, NoProofs, ProofSystem};
pub use registry::{Genesis, Outcome, Registry};
pub use sync::{Pending, Summary};

/// Migraciones de `services/registry/migrations`, embebidas al compilar.
pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!();
