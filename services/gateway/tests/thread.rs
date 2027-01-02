//! Conversaciones, republicaciones y borrado (F1-T09).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use axum::http::StatusCode;
use serde_json::{Value, json};
use social_core::vectors::T0;
use sqlx::PgPool;

use common::world::{Gateway, about, refused, say};

/// La conversación sin los contadores ni los autores, que se prueban en `accounts.rs`, y sin nada moderado.
async fn said(g: &Gateway, id: &str) -> Value {
    let mut page = common::without_proofs(g.thread(id).await);
    let fields = page.as_object_mut().unwrap();
    assert!(fields.remove("posts").is_some_and(|posts| posts.is_array()));
    assert_eq!(fields.remove("authors"), Some(json!([])));
    assert_eq!(fields.remove("moderated"), Some(json!([])));
    page
}

#[sqlx::test]
async fn a_conversation_is_read_whole_from_any_of_its_posts(pool: PgPool) {
    let g = Gateway::new(pool).await;
    let root = g.say(&g.ana, T0, "raíz", None).await;
    let one = g
        .say(&g.beto, T0 + 1, "uno", Some((&root.id, &root.id)))
        .await;
    let two = g
        .say(&g.ana, T0 + 2, "dos", Some((&one.id, &root.id)))
        .await;
    let other = g
        .say(&g.beto, T0 + 3, "otra", Some((&root.id, &root.id)))
        .await;
    let _elsewhere = g.say(&g.beto, T0 + 4, "aparte", None).await;

    let replies = json!([one.raw, two.raw, other.raw]);
    assert_eq!(
        said(&g, &root.id).await,
        json!({ "path": [root.raw], "replies": replies, "deleted": [] })
    );
    assert_eq!(
        said(&g, &two.id).await,
        json!({ "path": [root.raw, one.raw, two.raw], "replies": replies, "deleted": [] })
    );
}

/// Con una cadena larga se dan la primera y las más cercanas.
#[sqlx::test]
async fn a_long_path_keeps_the_first_and_the_closest(pool: PgPool) {
    let g = Gateway::new(pool).await;
    let root = g.say(&g.ana, T0, "0", None).await;
    let mut chain = vec![root.raw.clone()];
    let mut last = root.id.clone();
    for n in 1..=10 {
        let next = g
            .say(&g.beto, T0 + n, &n.to_string(), Some((&last, &root.id)))
            .await;
        chain.push(next.raw);
        last = next.id;
    }
    let path = &g.thread(&last).await["path"];
    let expected = [&chain[..1], &chain[4..]].concat();
    assert_eq!(path, &json!(expected));
}

#[sqlx::test]
async fn pages_of_a_conversation_have_no_gaps(pool: PgPool) {
    let g = Gateway::new(pool).await;
    let root = g.say(&g.ana, T0, "raíz", None).await;
    let mut expected = Vec::new();
    for n in 0..7 {
        // De a dos por segundo: dentro del mismo, manda el id.
        let at = T0 + n / 2;
        let reply = g
            .say(&g.beto, at, &n.to_string(), Some((&root.id, &root.id)))
            .await;
        expected.push((at, reply.id, reply.raw));
    }
    expected.sort();
    let expected: Vec<_> = expected.into_iter().map(|(_, _, raw)| raw).collect();
    for limit in [1, 3, 7] {
        let (mut seen, mut cursor, mut first) = (Vec::new(), String::new(), true);
        loop {
            let uri = format!("/v1/events/{}/thread?limit={limit}{cursor}", root.id);
            let (_, page) = g.get(&uri).await;
            assert_eq!(page["path"].as_array().unwrap().len(), usize::from(first));
            first = false;
            seen.extend(serde_json::from_value::<Vec<String>>(page["replies"].clone()).unwrap());
            match page.get("next") {
                Some(next) => cursor = format!("&cursor={}", next.as_str().unwrap()),
                None => break,
            }
        }
        assert_eq!(seen, expected, "limit {limit}");
    }
}

#[sqlx::test]
async fn a_thread_that_is_not_there_or_a_bad_query(pool: PgPool) {
    let g = Gateway::new(pool).await;
    let root = g.say(&g.ana, T0, "raíz", None).await;
    let repost = about(&g.beto, "post.repost", T0, &root.id);
    let repost = g.send(&repost).await.unwrap();
    for id in ["nada", &"0".repeat(64), &repost] {
        let (status, body) = g.get(&format!("/v1/events/{id}/thread")).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{id}");
        assert_eq!(body["error"]["code"], "E_NOT_FOUND");
    }
    for query in ["limit=0", "limit=51", "limit=MARCA", "cursor=MARCA"] {
        let (status, body) = g
            .get(&format!("/v1/events/{}/thread?{query}", root.id))
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}");
        assert_eq!(body["error"]["code"], "E_QUERY_INVALID");
        assert!(!body.to_string().contains("MARCA"));
    }
}

#[sqlx::test]
async fn replies_and_reposts_need_something_that_is_there(pool: PgPool) {
    let g = Gateway::new(pool).await;
    let nothing = "0".repeat(64);
    let unknown = refused(StatusCode::BAD_REQUEST, "E_TARGET_UNKNOWN");
    let root = g.say(&g.ana, T0, "raíz", None).await;
    let reply = g
        .say(&g.beto, T0, "respuesta", Some((&root.id, &root.id)))
        .await;

    let lost = say(&g.beto, T0, "a nadie", Some((&nothing, &nothing)));
    assert_eq!(g.send(&lost).await, unknown);
    // La raíz es la de aquello a lo que se responde, no otra.
    let astray = say(&g.beto, T0, "perdida", Some((&reply.id, &reply.id)));
    let mismatch = refused(StatusCode::BAD_REQUEST, "E_ROOT_MISMATCH");
    assert_eq!(g.send(&astray).await, mismatch);

    let repost = about(&g.beto, "post.repost", T0, &root.id);
    let repost = g.send(&repost).await.unwrap();
    for target in [&nothing, &repost] {
        let raw = about(&g.ana, "post.repost", T0, target);
        assert_eq!(g.send(&raw).await, unknown);
    }
    assert_eq!(g.count("SELECT count(*) FROM reposts").await, 1);
    // De lo rechazado no queda nada.
    assert_eq!(g.count("SELECT count(*) FROM events").await, 3);
}

/// La decisión del responsable (ADR-055): el contenido se elimina y lo de los demás se queda.
#[sqlx::test]
async fn deleting_removes_the_content_and_keeps_what_others_said(pool: PgPool) {
    let g = Gateway::new(pool).await;
    let root = g.say(&g.ana, T0, "me arrepiento", None).await;
    let one = g
        .say(&g.beto, T0 + 1, "uno", Some((&root.id, &root.id)))
        .await;
    let two = g
        .say(&g.ana, T0 + 2, "dos", Some((&one.id, &root.id)))
        .await;
    g.send(&about(&g.beto, "post.repost", T0, &root.id))
        .await
        .unwrap();

    let grave = g.delete(&g.ana, &root.id).await;
    let left: (bool, bool, Vec<u8>) = sqlx::query_as(
        "SELECT raw IS NULL, deleted_at IS NOT NULL, deleted_by FROM events WHERE id = $1",
    )
    .bind(hex::decode(&root.id).unwrap())
    .fetch_one(&g.pool)
    .await
    .unwrap();
    assert_eq!(left, (true, true, hex::decode(&grave.id).unwrap()));
    assert_eq!(g.count("SELECT count(*) FROM posts").await, 2);
    assert_eq!(g.count("SELECT count(*) FROM post_zones").await, 0);
    assert_eq!(g.count("SELECT count(*) FROM reposts").await, 0);
    let (_, feed) = g.get("/v1/feed?zone=z_global").await;
    assert_eq!(
        common::without_proofs(feed),
        json!({ "events": [], "posts": [], "authors": [] })
    );
    let (status, _) = g.get(&format!("/v1/events/{}", root.id)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // En su hueco queda la lápida, se pregunte por donde se pregunte.
    let replies = json!([one.raw, two.raw]);
    let gone = json!([grave.raw]);
    assert_eq!(
        said(&g, &root.id).await,
        json!({ "path": [], "replies": replies, "deleted": gone })
    );
    assert_eq!(
        said(&g, &two.id).await,
        json!({ "path": [one.raw, two.raw], "replies": replies, "deleted": gone })
    );

    // Volver a subirla no la resucita.
    assert_eq!(g.send(&root.raw).await.unwrap(), root.id);
    let (status, _) = g.get(&format!("/v1/events/{}", root.id)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    // Y ya no se le puede responder ni borrarla otra vez.
    let unknown = refused(StatusCode::BAD_REQUEST, "E_TARGET_UNKNOWN");
    let late = say(&g.beto, T0, "tarde", Some((&root.id, &root.id)));
    assert_eq!(g.send(&late).await, unknown);
    let again = about(&g.ana, "post.delete", T0 + 1, &root.id);
    assert_eq!(g.send(&again).await, unknown);
    // Pero la conversación sigue abierta.
    g.say(&g.beto, T0 + 3, "sigo", Some((&two.id, &root.id)))
        .await;
}

#[sqlx::test]
async fn deleting_a_reply_in_the_middle_loses_no_other(pool: PgPool) {
    let g = Gateway::new(pool).await;
    let root = g.say(&g.ana, T0, "raíz", None).await;
    let one = g
        .say(&g.beto, T0 + 1, "uno", Some((&root.id, &root.id)))
        .await;
    let two = g
        .say(&g.ana, T0 + 2, "dos", Some((&one.id, &root.id)))
        .await;
    let grave = g.delete(&g.beto, &one.id).await;
    let page = json!({ "path": [root.raw], "replies": [two.raw], "deleted": [grave.raw] });
    assert_eq!(said(&g, &root.id).await, page);
    let page = json!({ "path": [root.raw, two.raw], "replies": [two.raw], "deleted": [grave.raw] });
    assert_eq!(said(&g, &two.id).await, page);
    let page = json!({ "path": [], "replies": [], "deleted": [grave.raw] });
    assert_eq!(said(&g, &one.id).await, page);
}

#[sqlx::test]
async fn only_the_author_deletes_and_only_posts_and_reposts(pool: PgPool) {
    let g = Gateway::new(pool).await;
    let root = g.say(&g.ana, T0, "raíz", None).await;
    let theirs = about(&g.beto, "post.delete", T0, &root.id);
    let forbidden = refused(StatusCode::FORBIDDEN, "E_NOT_AUTHOR");
    assert_eq!(g.send(&theirs).await, forbidden);
    let (status, _) = g.get(&format!("/v1/events/{}", root.id)).await;
    assert_eq!(status, StatusCode::OK);

    let repost = about(&g.beto, "post.repost", T0, &root.id);
    let repost = g.send(&repost).await.unwrap();
    let undo = g.delete(&g.beto, &repost).await;
    assert_eq!(g.count("SELECT count(*) FROM reposts").await, 0);
    assert_eq!(g.count("SELECT count(*) FROM posts").await, 1);

    let unknown = refused(StatusCode::BAD_REQUEST, "E_TARGET_UNKNOWN");
    for target in [undo.id, "0".repeat(64)] {
        let raw = about(&g.beto, "post.delete", T0, &target);
        assert_eq!(g.send(&raw).await, unknown);
    }
}

/// Si alguien responde mientras se borra, o la respuesta llega antes y se queda, o se rechaza.
#[sqlx::test]
async fn replying_and_deleting_at_once_do_not_clash(pool: PgPool) {
    let g = Gateway::new(pool).await;
    for n in 0..10 {
        let root = g.say(&g.ana, T0 + n, "raíz", None).await;
        let reply = say(&g.beto, T0 + n, "respuesta", Some((&root.id, &root.id)));
        let delete = about(&g.ana, "post.delete", T0 + n, &root.id);
        let (replied, deleted) = tokio::join!(g.send(&reply), g.send(&delete));
        deleted.unwrap();
        let shown = g.thread(&root.id).await["replies"]
            .as_array()
            .unwrap()
            .len();
        match replied {
            Ok(_) => assert_eq!(shown, 1),
            other => {
                assert_eq!(other, refused(StatusCode::BAD_REQUEST, "E_TARGET_UNKNOWN"));
                assert_eq!(shown, 0);
            }
        }
    }
}
