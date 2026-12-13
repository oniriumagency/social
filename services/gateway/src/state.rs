//! Estado compartido de los manejadores.

use std::sync::Arc;

use sqlx::PgPool;

use crate::partitions::now_unix;

/// Reloj de la pasarela en segundos Unix. Se puede sustituir en pruebas.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// Llaves públicas con papel en la validación (`docs/06` §4, «Quién firma»).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Keys {
    /// Llaves del registro.
    pub registry: Vec<[u8; 32]>,
    /// Llaves de los operadores.
    pub operator: Vec<[u8; 32]>,
}

/// Estado de la API.
#[derive(Clone)]
pub struct AppState {
    /// Grupo de conexiones a PostgreSQL.
    pub pool: PgPool,
    /// Llaves del registro y de los operadores.
    pub keys: Arc<Keys>,
    /// Reloj para el paso 7 de la validación.
    pub clock: Clock,
}

impl AppState {
    /// Estado con el reloj del sistema.
    pub fn new(pool: PgPool, keys: Keys) -> Self {
        Self {
            pool,
            keys: Arc::new(keys),
            clock: Arc::new(now_unix),
        }
    }

    /// El mismo estado con otro reloj.
    #[must_use]
    pub fn with_clock(mut self, clock: impl Fn() -> i64 + Send + Sync + 'static) -> Self {
        self.clock = Arc::new(clock);
        self
    }
}
