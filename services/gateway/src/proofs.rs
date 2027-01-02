//! Los comprobantes que acompañan a los eventos (F1-T22, ADR-065): quién le dio permiso a cada
//! dispositivo y qué nivel tenía cada cuenta. Con ellos la app no tiene que creerle a la
//! pasarela.

use std::collections::BTreeSet;

use serde::Serialize;
use utoipa::ToSchema;

use crate::db::DbError;
use crate::error::{ApiCode, ApiError};
use crate::feed::{text, unreadable};
use crate::levels::{self, Question};
use crate::state::AppState;

/// Lo que hace falta para comprobar quién firma unos eventos y con qué nivel. Cada uno va como
/// texto con sus bytes exactos.
#[derive(Debug, Default, Serialize, ToSchema)]
pub struct Proofs {
    /// Los `device.grant` de los dispositivos que los firmaron.
    pub grants: Vec<String>,
    /// Las entradas de la lista pública que dan el nivel de sus cuentas en ese instante
    /// (`account` y `rotate`), confirmadas por los testigos y sin la prueba de pertenencia.
    pub entries: Vec<String>,
}

/// Comprobantes de los eventos `ids` y de los `account.profile` de sus autores.
pub(crate) async fn proofs(state: &AppState, ids: &[Vec<u8>]) -> Result<Proofs, ApiError> {
    Ok(proofs_and_level(state, ids, None).await?.0)
}

/// Como [`proofs`], y además el nivel de una cuenta en un instante, también con su comprobante.
pub(crate) async fn proofs_and_level(
    state: &AppState,
    ids: &[Vec<u8>],
    asked: Option<Question>,
) -> Result<(Proofs, Option<u8>), ApiError> {
    let db = |e: sqlx::Error| internal(&DbError::from_sqlx("E_DB", &e));
    let signed = sqlx::query!(
        "SELECT DISTINCT account, created_at FROM events
         WHERE id = ANY($1)
            OR id IN (SELECT event_id FROM profiles
                      WHERE account IN (SELECT account FROM events WHERE id = ANY($1)))",
        ids
    )
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;
    // El mismo permiso que se usó al admitir el evento: el más reciente de entonces. Si la
    // cuenta dio varios en ese segundo van todos, que no estorban.
    let grants = sqlx::query_scalar!(
        r#"SELECT DISTINCT g.raw AS "raw!"
           FROM events e
             CROSS JOIN LATERAL (
               SELECT d.granted_at FROM device_grants d
               WHERE d.account = e.account AND d.device = e.signer AND d.granted_at <= e.created_at
               ORDER BY d.granted_at DESC LIMIT 1) d
             JOIN events g ON g.account = e.account AND g.kind = 'device.grant'
               AND g.created_at = d.granted_at
           WHERE e.id = ANY($1)
              OR e.id IN (SELECT event_id FROM profiles
                          WHERE account IN (SELECT account FROM events WHERE id = ANY($1)))"#,
        ids
    )
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;

    let mut questions: Vec<Question> = asked.into_iter().collect();
    for event in signed {
        let account: Result<[u8; 32], _> = event.account.try_into();
        let account = account.map_err(|_| internal(&unreadable()))?;
        questions.push((account, event.created_at));
    }
    let mut level = None;
    let mut entries = BTreeSet::new();
    if !questions.is_empty() {
        let answers = match &state.levels {
            Some(file) => levels::prove(file, &questions).await,
            None => Err(std::io::ErrorKind::NotConnected.into()),
        };
        // Sin la lista no se puede demostrar nada, y la app no enseñaría lo que no comprueba:
        // es mejor decirlo que entregar una página que parecería vacía.
        let answers = answers.map_err(|err| {
            tracing::error!(
                code = "E_LEVEL_UNAVAILABLE",
                error = %err.kind(),
                "cannot ask the public list for proofs"
            );
            ApiError::new(
                ApiCode::LevelUnavailable,
                "no se pudo consultar el nivel de las cuentas",
            )
        })?;
        if asked.is_some() {
            level = answers.first().and_then(|(level, _)| *level);
        }
        entries.extend(answers.into_iter().flat_map(|(_, entries)| entries));
    }
    let texts = |raws: Vec<Vec<u8>>| raws.into_iter().map(text).collect::<Result<Vec<_>, _>>();
    let proofs = Proofs {
        grants: texts(grants).map_err(|e| internal(&e))?,
        entries: texts(entries.into_iter().collect()).map_err(|e| internal(&e))?,
    };
    Ok((proofs, level))
}

fn internal(err: &DbError) -> ApiError {
    tracing::error!(code = err.code, error = %err.detail, "proof lookup failed");
    ApiError::internal()
}
