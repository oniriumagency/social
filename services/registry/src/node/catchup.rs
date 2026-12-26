//! Ponerse al día con otro nodo (`docs/06` §11.8). Todo lo que manda el otro se comprueba:
//! puede ocultar algo o hacer perder tiempo, pero no colar nada.

use std::sync::atomic::Ordering;

use social_core::list::{MAX_CUT_BYTES, confirmed_digest};
use social_link::TransportKey;
use tokio::sync::Semaphore;

use super::Inner;
use super::wire::{PART_BYTES, Reply, Request};
use crate::{RegistryError, Summary};

type Id = [u8; 32];

impl Inner {
    /// Sirve para ponerse al día: es un nodo configurado o un testigo vigente. De los demás no
    /// se puede fiar nadie para saber si falta algo, y podrían ocupar todos los turnos.
    async fn is_reference(&self, peer: &TransportKey) -> bool {
        let Some((_, node)) = self.identified().into_iter().find(|(p, _)| p == peer) else {
            return false;
        };
        self.known.iter().any(|k| k.key == node)
            || matches!(self.registry.witnesses().await, Ok((_, w)) if w.contains(&node))
    }

    /// Se pone al día con un nodo de referencia. Si lo consigue, lo anota. De los demás solo
    /// toma los cambios de testigos.
    pub(super) async fn catch_up(&self, peer: TransportKey) {
        if !self.is_reference(&peer).await {
            let changes = self.pull_witness_changes(peer);
            // Si se corta, la próxima vez sigue donde quedó.
            let _ = tokio::time::timeout(super::CATCH_UP_LIMIT, changes).await;
            return;
        }
        // Pocas a la vez: descargar lo mismo de todos los nodos no sirve de nada.
        let Ok(_turn) = self.catching_up.acquire().await else {
            return;
        };
        let session = tokio::time::timeout(super::CATCH_UP_LIMIT, self.pull(peer));
        if let Ok(Ok(true)) = session.await {
            self.synced_at.store(self.now(), Ordering::Relaxed);
        }
    }

    /// Toma los cambios de testigos de un nodo que no es de referencia. Van firmados por los
    /// testigos anteriores o por la llave de emergencia, así que da igual quién los traiga. Sin
    /// esto, quien tenga de testigo a un ladrón nunca sabría que ya se nombró a otro. No dice
    /// nada de si falta algo más.
    async fn pull_witness_changes(&self, peer: TransportKey) -> Result<(), RegistryError> {
        let Some(theirs) = self.summary_of(peer).await else {
            return Ok(());
        };
        for number in 2..=theirs.set {
            if !self
                .pull_witness_set(peer, number, Some(&self.changing))
                .await?
            {
                break;
            }
        }
        Ok(())
    }

    /// Verdadero si este nodo tiene ya todo lo que tiene `peer`.
    async fn pull(&self, peer: TransportKey) -> Result<bool, RegistryError> {
        let Some(theirs) = self.summary_of(peer).await else {
            return Ok(false);
        };
        let mut mine = self.registry.summary().await?;
        if mine == theirs {
            return Ok(true);
        }
        for number in 2..=theirs.set {
            if !self.pull_witness_set(peer, number, None).await? {
                return Ok(false);
            }
        }
        if mine.set != theirs.set || mine.set_id != theirs.set_id {
            mine = self.registry.summary().await?;
        }
        if mine.set > theirs.set {
            // El que está atrasado es el otro.
            return Ok(true);
        }
        let below = theirs.set.saturating_add(1);
        let mut after = [0; 32];
        loop {
            let Some(page) = self.page(peer, below, after).await else {
                return Ok(false);
            };
            let Some(last) = page.last() else { break };
            after = *last;
            if !self.download(peer, &page, below).await? {
                return Ok(false);
            }
        }
        Ok(self.registry.settle(self.now()).await? == 0)
    }

    async fn summary_of(&self, peer: TransportKey) -> Option<Summary> {
        match self.call(peer, &Request::Summary).await? {
            Reply::Summary(summary) => Some(summary),
            _ => None,
        }
    }

    /// Aplica el cambio de testigos `number` del otro nodo, si no es el que ya hay. Con
    /// `turns`, espera turno solo cuando ya comprobó que el cambio es bueno: así no los ocupa
    /// quien no trae nada.
    async fn pull_witness_set(
        &self,
        peer: TransportKey,
        number: i64,
        turns: Option<&Semaphore>,
    ) -> Result<bool, RegistryError> {
        let request = Request::WitnessSet(number);
        let Some(Reply::WitnessSet(raw)) = self.call(peer, &request).await else {
            return Ok(false);
        };
        let Some(pending) = self.registry.check_witness_set(&raw, number).await? else {
            return Ok(true);
        };
        let _turn = match turns {
            Some(turns) => match turns.acquire().await {
                Ok(turn) => Some(turn),
                Err(_) => return Ok(false),
            },
            None => None,
        };
        // La cuenta va firmada en el cambio, así que limita lo que el otro puede mandar.
        let mut ids: Vec<Id> = Vec::new();
        let mut after = [0; 32];
        while i64::try_from(ids.len()).is_ok_and(|n| n < pending.count) {
            match self.page(peer, number, after).await.as_deref() {
                Some(page @ [.., last]) => {
                    after = *last;
                    ids.extend_from_slice(page);
                }
                _ => return Ok(false),
            }
        }
        // Antes de descargar nada.
        if confirmed_digest(&ids) != pending.digest || !self.download(peer, &ids, number).await? {
            return Ok(false);
        }
        if !pending.replaces {
            // Una a una; si se corta aquí, la próxima vez sigue donde quedó.
            self.registry.settle(self.now()).await?;
        }
        self.registry
            .apply_witness_set(&raw, &ids, self.now())
            .await?;
        Ok(true)
    }

    /// Una página de identificadores, que siempre avanza.
    async fn page(&self, peer: TransportKey, below: i64, after: Id) -> Option<Vec<Id>> {
        match self.call(peer, &Request::Ids { below, after }).await? {
            Reply::Ids(ids)
                if ids.first().is_none_or(|first| *first > after)
                    && ids.is_sorted_by(|a, b| a < b) =>
            {
                Some(ids)
            }
            _ => None,
        }
    }

    /// Descarga y deja en espera las entradas de `ids` que faltan.
    async fn download(
        &self,
        peer: TransportKey,
        ids: &[Id],
        below: i64,
    ) -> Result<bool, RegistryError> {
        for id in self.registry.missing(ids, below).await? {
            let Some(raw) = self.entry(peer, id).await else {
                return Ok(false);
            };
            self.registry.stage(&raw, &id).await?;
        }
        Ok(true)
    }

    async fn entry(&self, peer: TransportKey, id: Id) -> Option<Vec<u8>> {
        let mut raw = Vec::new();
        loop {
            let offset = u32::try_from(raw.len()).ok()?;
            let request = Request::Entry { id, offset };
            let Reply::Part { total, bytes } = self.call(peer, &request).await? else {
                return None;
            };
            if add_part(&mut raw, total, &bytes)? {
                return Some(raw);
            }
        }
    }

    async fn call(&self, peer: TransportKey, request: &Request) -> Option<Reply> {
        Reply::decode(&self.ask(peer, request.encode()).await?)
    }

    /// Contesta a quien se está poniendo al día.
    pub(super) async fn serve(&self, request: Request) -> Reply {
        self.lookup(request)
            .await
            .unwrap_or_else(|e| Reply::Error(e.code().to_owned()))
    }

    async fn lookup(&self, request: Request) -> Result<Reply, RegistryError> {
        Ok(match request {
            Request::Summary => Reply::Summary(self.registry.summary().await?),
            Request::WitnessSet(number) => match self.registry.witness_set(number).await? {
                Some(raw) => Reply::WitnessSet(raw),
                None => Reply::Missing,
            },
            Request::Ids { below, after } => Reply::Ids(
                self.registry
                    .ids_page(below, &after, super::wire::IDS_PER_PAGE)
                    .await?,
            ),
            Request::Entry { id, offset } => {
                part(&self.registry.entry(&id).await?.unwrap_or_default(), offset)
            }
            Request::Hello(_) | Request::Sign(_) | Request::Confirmed(_) => Reply::Missing,
        })
    }
}

/// El trozo de una entrada que empieza en `offset`.
fn part(raw: &[u8], offset: u32) -> Reply {
    let rest = usize::try_from(offset).ok().and_then(|n| raw.get(n..));
    match (rest, u32::try_from(raw.len())) {
        (Some(rest @ [_, ..]), Ok(total)) => Reply::Part {
            total,
            bytes: rest.iter().take(PART_BYTES).copied().collect(),
        },
        _ => Reply::Missing,
    }
}

/// Une un trozo a lo que ya llegó. Verdadero si con él termina; `None` si no encaja.
fn add_part(raw: &mut Vec<u8>, total: u32, bytes: &[u8]) -> Option<bool> {
    let total = usize::try_from(total).ok()?;
    raw.extend_from_slice(bytes);
    if bytes.is_empty() || total > MAX_CUT_BYTES || raw.len() > total {
        return None;
    }
    Some(raw.len() == total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_large_entry_travels_in_parts() {
        let original: Vec<u8> = (0..PART_BYTES * 2 + 7).map(|i| (i % 251) as u8).collect();
        let mut raw = Vec::new();
        let mut parts = 0;
        loop {
            let reply = part(&original, u32::try_from(raw.len()).unwrap_or(u32::MAX));
            // Cabe en un mensaje del portero.
            assert!(reply.encode().len() <= social_link::MAX_BODY_BYTES);
            let Reply::Part { total, bytes } = reply else {
                panic!("falta un trozo");
            };
            parts += 1;
            match add_part(&mut raw, total, &bytes) {
                Some(true) => break,
                Some(false) => {}
                None => panic!("no encaja"),
            }
        }
        assert_eq!((parts, raw == original), (3, true));
        assert_eq!(part(&original, u32::MAX), Reply::Missing);
        assert_eq!(part(&[], 0), Reply::Missing);
    }

    #[test]
    fn a_part_that_does_not_fit_is_refused() {
        assert_eq!(add_part(&mut Vec::new(), 4, &[]), None);
        assert_eq!(add_part(&mut vec![1; 3], 4, &[1, 2]), None);
        assert_eq!(add_part(&mut Vec::new(), u32::MAX, &[1]), None);
    }
}
