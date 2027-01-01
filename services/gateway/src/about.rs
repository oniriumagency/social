//! Lo que acompaña a una lista de publicaciones (F1-T10): quién las escribió y sus contadores.

use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;

use crate::db::DbError;
use crate::feed::text;

/// Tamaño de los perfiles de una página como mucho. Los que no quepan se piden aparte.
pub const MAX_AUTHORS_BYTES: usize = 128 * 1024;

/// Lo que la pasarela sabe de una publicación. No va firmado: es lo que ella cuenta.
#[derive(Debug, Serialize, ToSchema)]
pub struct PostInfo {
    /// Identificador de la publicación.
    pub id: String,
    /// Nivel de la cuenta cuando la publicó.
    #[schema(minimum = 1, maximum = 3)]
    pub level: i16,
    /// Respuestas directas, sin las ocultas.
    pub replies: i64,
    /// Cuentas que la han republicado.
    pub reposts: i64,
    /// Cuentas a las que les gusta.
    pub likes: i64,
}

/// Los datos de las publicaciones `ids` y los `account.profile` de quienes firman esos eventos.
/// Entre `ids` puede haber republicaciones: solo aportan a su autor.
pub(crate) async fn about(
    pool: &PgPool,
    ids: &[Vec<u8>],
) -> Result<(Vec<PostInfo>, Vec<String>), DbError> {
    let db = |e: sqlx::Error| DbError::from_sqlx("E_DB", &e);
    let posts = sqlx::query!(
        r#"SELECT p.id, p.level,
                  (SELECT count(*) FROM posts r WHERE r.reply_to = p.id
                     AND NOT EXISTS (SELECT 1 FROM moderation m
                                     WHERE m.target = r.id AND m.action = 'hide')) AS "replies!",
                  (SELECT count(DISTINCT r.account) FROM reposts r WHERE r.target = p.id)
                    AS "reposts!",
                  (SELECT count(*) FROM reactions r WHERE r.target = p.id AND r.liked) AS "likes!"
           FROM posts p WHERE p.id = ANY($1) ORDER BY p.id"#,
        ids
    )
    .fetch_all(pool)
    .await
    .map_err(db)?
    .into_iter()
    .map(|p| PostInfo {
        id: hex::encode(p.id),
        level: p.level,
        replies: p.replies,
        reposts: p.reposts,
        likes: p.likes,
    })
    .collect();
    let mut bytes = 0;
    let authors = sqlx::query_scalar!(
        r#"SELECT e.raw AS "raw!" FROM profiles f JOIN events e ON e.id = f.event_id
           WHERE f.account IN (SELECT account FROM events WHERE id = ANY($1))
           ORDER BY octet_length(e.raw), f.account"#,
        ids
    )
    .fetch_all(pool)
    .await
    .map_err(db)?
    .into_iter()
    .take_while(|raw| {
        bytes += raw.len();
        bytes <= MAX_AUTHORS_BYTES
    })
    .map(text)
    .collect::<Result<_, _>>()?;
    Ok((posts, authors))
}
