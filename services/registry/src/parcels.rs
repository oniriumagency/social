//! El buzón de las invitaciones (`docs/06` §11.12, ADR-045 y ADR-046): paquetes cifrados que
//! esperan a que el invitado los recoja.
//!
//! El nodo no los puede abrir. Tampoco anota quién los deja ni quién los recoge, ni a qué
//! hora.

use social_core::PARCEL_LEN;
use social_core::list::{INVITE_VALIDITY, MARK, next_mark};

use crate::{Registry, RegistryError};

/// Paquetes que admite de la app a la vez, unos 512 MiB. Como no se sabe quién deja cada uno,
/// es lo único que impide llenar el disco.
pub(crate) const MAX_PARCELS: i64 = 2_048;

/// Qué pasó con un paquete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kept {
    /// Está guardado, ahora o desde antes.
    Stored,
    /// No mide lo que mide todo paquete.
    WrongSize,
    /// Hay otro distinto con ese nombre. Se conserva el primero.
    Taken,
    /// No caben más por ahora.
    Full,
}

impl Registry {
    /// Guarda un paquete hasta que venza su invitación. Repetirlo no cambia nada.
    ///
    /// `max` es cuántos puede haber para admitir uno más. Sin él, no hay tope.
    ///
    /// # Errors
    /// Un fallo de la base de datos.
    pub async fn keep_parcel(
        &self,
        name: &[u8; 32],
        parcel: &[u8],
        now: i64,
        max: Option<i64>,
    ) -> Result<Kept, RegistryError> {
        if parcel.len() != PARCEL_LEN {
            return Ok(Kept::WrongSize);
        }
        let mut tx = self.pool.begin().await?;
        // Uno a la vez, para que la cuenta sea exacta. Leer no espera.
        sqlx::query("LOCK TABLE invite_parcels IN SHARE ROW EXCLUSIVE MODE")
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM invite_parcels WHERE gone_at <= $1")
            .bind(now)
            .execute(&mut *tx)
            .await?;
        let same: Option<bool> =
            sqlx::query_scalar("SELECT parcel = $2 FROM invite_parcels WHERE box = $1")
                .bind(&name[..])
                .bind(parcel)
                .fetch_optional(&mut *tx)
                .await?;
        let kept = match same {
            Some(true) => Kept::Stored,
            Some(false) => Kept::Taken,
            None => {
                let count: i64 = sqlx::query_scalar("SELECT count(*) FROM invite_parcels")
                    .fetch_one(&mut *tx)
                    .await?;
                if max.is_some_and(|max| count >= max) {
                    Kept::Full
                } else {
                    sqlx::query(
                        "INSERT INTO invite_parcels (box, parcel, gone_at) VALUES ($1, $2, $3)",
                    )
                    .bind(&name[..])
                    .bind(parcel)
                    // Con una hora fija de más, por si el reloj de quien invita va adelantado.
                    .bind(next_mark(now.saturating_add(INVITE_VALIDITY + MARK)))
                    .execute(&mut *tx)
                    .await?;
                    Kept::Stored
                }
            }
        };
        tx.commit().await?;
        Ok(kept)
    }

    /// El paquete que espera con ese nombre. Recogerlo no lo borra: si se corta la conexión,
    /// el invitado puede volver a pedirlo.
    ///
    /// # Errors
    /// Un fallo de la base de datos.
    pub async fn parcel(
        &self,
        name: &[u8; 32],
        now: i64,
    ) -> Result<Option<Vec<u8>>, RegistryError> {
        Ok(
            sqlx::query_scalar("SELECT parcel FROM invite_parcels WHERE box = $1 AND gone_at > $2")
                .bind(&name[..])
                .bind(now)
                .fetch_optional(&self.pool)
                .await?,
        )
    }

    /// Borra los paquetes vencidos. Devuelve cuántos.
    ///
    /// # Errors
    /// Un fallo de la base de datos.
    pub async fn drop_old_parcels(&self, now: i64) -> Result<u64, RegistryError> {
        Ok(
            sqlx::query("DELETE FROM invite_parcels WHERE gone_at <= $1")
                .bind(now)
                .execute(&self.pool)
                .await?
                .rows_affected(),
        )
    }
}
