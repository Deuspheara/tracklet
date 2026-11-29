//! Buried rows on a real Postgres (TRK-31): the text survives the delete and the restore, a
//! refused transaction buries nothing, and compaction drops old copies.
use bus::MemoryBus;
use model::*;
use protocol::*;
use sqlx::PgPool;
use std::sync::Arc;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

async fn buried_count(pool: &PgPool, ws: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM deleted_rows WHERE workspace_id = $1")
        .bind(ws)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_deleted_comment_comes_back_with_the_text_written_meanwhile(pool: PgPool) {
    let store = PgStore::new(pool.clone());
    let e = Engine::new(
        Arc::new(store.clone()),
        Arc::new(MemoryBus::new()),
        Arc::new(SystemClock),
    );
    let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
    let ctx = user_ctx(w.ws, w.owner);
    let (issue, id) = (Uuid::now_v7(), Uuid::now_v7());
    let body = richtext::from_plain("ship it");
    let comment = Op::Insert {
        model: ModelKind::Comment,
        id,
        fields: Comment {
            id,
            team_id: w.team,
            issue_id: issue,
            author_id: w.owner,
            body: LoroBytes(body.clone()),
            parent_id: None,
            created_at: 0,
        }
        .to_fields(),
    };
    let new_issue = Op::Insert {
        model: ModelKind::Issue,
        id: issue,
        fields: new_issue_fields(w.team, w.states[1], w.owner, "i", "a0"),
    };
    let r = e.mutate(&ctx, tx(vec![new_issue, comment.clone()])).await;
    assert!(matches!(r.unwrap(), ServerMsg::Ack { .. }));
    let delete = Op::Delete {
        model: ModelKind::Comment,
        id,
    };

    // A refused transaction leaves no copy behind.
    let bad = Op::Update {
        model: ModelKind::Issue,
        id: issue,
        fields: Fields::from([("priority".into(), Value::Int(99))]),
    };
    let r = e.mutate(&ctx, tx(vec![delete.clone(), bad])).await.unwrap();
    assert!(matches!(r, ServerMsg::Nack { .. }));
    assert_eq!(buried_count(&pool, w.ws).await, 0);

    e.mutate(&ctx, tx(vec![delete.clone()])).await.unwrap();
    assert_eq!(buried_count(&pool, w.ws).await, 1);
    let (update, _) = richtext::edit(&body, 7, 0, " on Monday");
    let late = Op::LoroUpdate {
        model: ModelKind::Comment,
        id,
        field: "body".into(),
        update,
    };
    let before = store.last_sync_id(w.ws).await.unwrap();
    let r = e.mutate(&ctx, tx(vec![late])).await.unwrap();
    assert!(matches!(r, ServerMsg::Ack { .. }));
    assert_eq!(
        store.last_sync_id(w.ws).await.unwrap(),
        before,
        "nothing is published for a deleted row"
    );

    let r = e.mutate(&ctx, tx(vec![comment])).await.unwrap();
    assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
    let row = store
        .get(w.ws, ModelKind::Comment, id)
        .await
        .unwrap()
        .unwrap();
    let Some(Value::Bytes(restored)) = row.get("body") else {
        panic!("no body")
    };
    assert_eq!(richtext::to_plain(restored), "ship it on Monday");
    assert_eq!(buried_count(&pool, w.ws).await, 0);

    // Old copies are dropped by compaction.
    e.mutate(&ctx, tx(vec![delete])).await.unwrap();
    store.compact(w.ws, 1).await.unwrap();
    assert_eq!(buried_count(&pool, w.ws).await, 1, "recent copies stay");
    sqlx::query("UPDATE deleted_rows SET deleted_at = now() - interval '31 days'")
        .execute(&pool)
        .await
        .unwrap();
    store.compact(w.ws, 1).await.unwrap();
    assert_eq!(buried_count(&pool, w.ws).await, 0);
}
