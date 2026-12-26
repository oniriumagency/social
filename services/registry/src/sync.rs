//! Ponerse al día (`docs/06` §11.8): comparar la lista con la de otro nodo, dejar en espera
//! lo que se descarga y guardarlo en orden.

use social_core::list::{Body, ListContext, check_entry, confirmed_digest};

use crate::error::core_error;
use crate::registry::successor;
use crate::store::{self, Id};
use crate::{Registry, RegistryError, RuleCode};

/// Resumen de una lista. Dos nodos con la misma lista tienen el mismo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Summary {
    /// Conjunto de testigos vigente.
    pub set: i64,
    /// Identificador de ese cambio de testigos. Ceros en el conjunto 1.
    pub set_id: [u8; 32],
    /// [`confirmed_digest`] de todo lo confirmado.
    pub digest: [u8; 32],
}

/// Lo que hay que reunir para aplicar un cambio de testigos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pending {
    /// Cuántas entradas fija.
    pub count: i64,
    /// [`confirmed_digest`] de sus identificadores.
    pub digest: [u8; 32],
    /// Sustituye a un conjunto que este nodo ya aplicó.
    pub replaces: bool,
}

impl Registry {
    /// Resumen de la lista de este nodo.
    ///
    /// # Errors
    /// Un fallo de la base de datos.
    pub async fn summary(&self) -> Result<Summary, RegistryError> {
        let mut conn = self.pool.acquire().await?;
        let mut tx = store::snapshot(&mut conn).await?;
        let sets = store::load_sets(&mut tx, &self.genesis).await?;
        let set = sets.current();
        let set_id = match store::raw_witness_set(&mut tx, set).await? {
            Some(raw) => *check_entry(&raw, &sets)?.id(),
            None => [0; 32],
        };
        let digest = confirmed_digest(&store::confirmed_ids(&mut tx).await?);
        Ok(Summary {
            set,
            set_id,
            digest,
        })
    }

    /// Bytes del cambio de testigos `number`.
    ///
    /// # Errors
    /// Un fallo de la base de datos.
    pub async fn witness_set(&self, number: i64) -> Result<Option<Vec<u8>>, RegistryError> {
        let mut conn = self.pool.acquire().await?;
        store::raw_witness_set(&mut conn, number).await
    }

    /// Hasta `limit` identificadores confirmados por conjuntos anteriores a `below`, en orden
    /// y después de `after`.
    ///
    /// # Errors
    /// Un fallo de la base de datos.
    pub async fn ids_page(
        &self,
        below: i64,
        after: &[u8; 32],
        limit: u16,
    ) -> Result<Vec<[u8; 32]>, RegistryError> {
        let mut conn = self.pool.acquire().await?;
        store::ids_page(&mut conn, below, after, i64::from(limit)).await
    }

    /// De `ids`, los que este nodo no tiene, ni guardados ni en espera, confirmados por un
    /// conjunto anterior a `below`.
    ///
    /// # Errors
    /// Un fallo de la base de datos.
    pub async fn missing(
        &self,
        ids: &[[u8; 32]],
        below: i64,
    ) -> Result<Vec<[u8; 32]>, RegistryError> {
        let mut conn = self.pool.acquire().await?;
        store::missing(&mut conn, ids, below).await
    }

    /// Comprueba que `raw` es el cambio de testigos `number` y que se puede aplicar sobre lo
    /// que hay. `None` si ya se aplicó.
    ///
    /// # Errors
    /// El código de la primera regla que falle.
    pub async fn check_witness_set(
        &self,
        raw: &[u8],
        number: i64,
    ) -> Result<Option<Pending>, RegistryError> {
        let mut conn = self.pool.acquire().await?;
        let mut tx = store::snapshot(&mut conn).await?;
        let sets = store::load_sets(&mut tx, &self.genesis).await?;
        let entry = check_entry(raw, &sets)?;
        // Uno ya aplicado con otro número no contesta a lo que se pidió.
        if !matches!(entry.body(), Body::WitnessSet(w) | Body::EmergencyWitnessSet(w) if w.number == number)
        {
            return Err(RuleCode::ListIncomplete.into());
        }
        let Some(set) = successor(&mut tx, &sets, &entry).await? else {
            return Ok(None);
        };
        // El anterior tiene que estar: sin él no se sabe qué falta.
        if sets.witness_set(number - 1).is_none() {
            return Err(RuleCode::ListIncomplete.into());
        }
        Ok(Some(Pending {
            count: set.confirmed_count,
            digest: set.confirmed_digest,
            replaces: number <= sets.current(),
        }))
    }

    /// Deja en espera la entrada confirmada `id`, descargada de otro nodo. Comprueba su forma
    /// y sus firmas; lo demás, al guardarla.
    ///
    /// # Errors
    /// El código de la primera regla que falle.
    pub async fn stage(&self, raw: &[u8], id: &[u8; 32]) -> Result<(), RegistryError> {
        let mut conn = self.pool.acquire().await?;
        let sets = store::load_sets(&mut conn, &self.genesis).await?;
        let entry = check_entry(raw, &sets)?;
        if entry.id() != id {
            return Err(core_error(social_core::ErrorCode::IdMismatch, "es otra entrada").into());
        }
        if entry.confirmation().is_none() {
            return Err(core_error(
                social_core::ErrorCode::WitnessQuorum,
                "la entrada no está confirmada",
            )
            .into());
        }
        store::stage(&mut conn, &entry, raw).await
    }

    /// Guarda lo que está en espera y ya se puede guardar. Devuelve cuántas siguen
    /// esperando algo que falta. Lo que no es válido se descarta.
    ///
    /// # Errors
    /// Un fallo de la base de datos.
    pub async fn settle(&self, now: i64) -> Result<usize, RegistryError> {
        // Lo que se guarda puede ser lo que esperaba otra de la misma hora.
        let mut before = usize::MAX;
        loop {
            let waiting = self.settle_once(now).await?;
            if waiting == 0 || waiting >= before {
                return Ok(waiting);
            }
            before = waiting;
        }
    }

    async fn settle_once(&self, now: i64) -> Result<usize, RegistryError> {
        let ids: Vec<Id> = store::staged_ids(&mut *self.pool.acquire().await?).await?;
        let mut waiting = 0;
        for id in ids {
            let raw = store::raw_staged(&mut *self.pool.acquire().await?, &id).await?;
            let Some(raw) = raw else { continue };
            match self.import(&raw, now).await {
                Err(e) if e.may_resolve() => {
                    waiting += 1;
                    continue;
                }
                Err(e @ (RegistryError::Db(_) | RegistryError::Corrupt(_))) => return Err(e),
                Ok(_) | Err(_) => {}
            }
            store::unstage(&mut *self.pool.acquire().await?, Some(&id)).await?;
        }
        Ok(waiting)
    }
}
