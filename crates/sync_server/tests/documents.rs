//! Documents: shared text, versions, followers, comments and who may change what.
use bus::MemoryBus;
use futures::executor::block_on;
use model::*;
use protocol::*;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

#[test]
fn edits_become_versions_and_followers_hear_of_others() {
    block_on(async {
        let store = MemStore::new();
        let clock = Arc::new(ManualClock::default());
        let e = Engine::new(
            Arc::new(store.clone()),
            Arc::new(MemoryBus::new()),
            clock.clone(),
        );
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        let bo = Uuid::now_v7();
        add_user(&e, &w, bo, "Bo", ROLE_MEMBER, &[w.team]).await;
        clock.0.store(1_000_000, Ordering::SeqCst);
        let (ann, bob) = (user_ctx(w.ws, w.owner), user_ctx(w.ws, bo));
        let apply = async |ctx: &AuthCtx, op: Op| e.mutate(ctx, tx(vec![op])).await.unwrap();
        let ok = |r: ServerMsg| assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
        let refused = |r: ServerMsg| assert!(matches!(r, ServerMsg::Nack { .. }), "{r:?}");

        let id = Uuid::now_v7();
        let first = richtext::from_plain("Plan");
        let doc = Document {
            id,
            team_id: Some(w.team),
            project_id: None,
            issue_id: None,
            title: "Rollout".into(),
            content: LoroBytes(first.clone()),
            creator_id: w.owner,
            created_at: 1,
            archived_at: None,
            is_template: false,
        };
        let insert = |model, id, fields| Op::Insert { model, id, fields };
        ok(apply(&ann, insert(ModelKind::Document, id, doc.to_fields())).await);
        let sub = document_subscription_id(w.owner, id);
        let follow = DocumentSubscription {
            id: sub,
            user_id: w.owner,
            document_id: id,
        };
        ok(apply(
            &ann,
            insert(ModelKind::DocumentSubscription, sub, follow.to_fields()),
        )
        .await);
        let versions = async || {
            store
                .by_index(w.ws, ModelKind::DocumentVersion, "document_id", id)
                .await
                .unwrap()
        };
        let told = async |user: Uuid| {
            let all = store
                .by_index(w.ws, ModelKind::Notification, "user_id", user)
                .await
                .unwrap();
            all.iter()
                .filter(|n| n.int("kind") == NOTIFICATION_DOCUMENT)
                .count()
        };
        assert_eq!(versions().await.len(), 1);

        // Two quick edits by Bo are one version, and Ann hears once.
        let mut content = first;
        for word in [" now", " please"] {
            let (update, next) = richtext::edit(&content, 4, 0, word);
            content = next;
            let op = Op::LoroUpdate {
                model: ModelKind::Document,
                id,
                field: "content".into(),
                update,
            };
            ok(apply(&bob, op).await);
        }
        assert_eq!(versions().await.len(), 2);
        assert_eq!((told(w.owner).await, told(bo).await), (1, 0));
        // Later on is another version.
        clock.0.fetch_add(11 * 60_000, Ordering::SeqCst);
        let title = Op::Update {
            model: ModelKind::Document,
            id,
            fields: Fields::from([("title".to_string(), Value::Str("Rollout v2".into()))]),
        };
        ok(apply(&bob, title).await);
        assert_eq!(versions().await.len(), 3);
        assert_eq!(told(w.owner).await, 2);

        // A comment is its author's; anyone who writes may resolve it.
        let cid = Uuid::now_v7();
        let comment = DocumentComment {
            id: cid,
            team_id: Some(w.team),
            document_id: id,
            author_id: bo,
            parent_id: None,
            quote: "Plan".into(),
            offset: 0,
            body: "Which plan?".into(),
            resolved_at: None,
            created_at: 2,
        };
        ok(apply(
            &bob,
            insert(ModelKind::DocumentComment, cid, comment.to_fields()),
        )
        .await);
        assert_eq!(told(w.owner).await, 3);
        let change = |field: &str, value: Value| Op::Update {
            model: ModelKind::DocumentComment,
            id: cid,
            fields: Fields::from([(field.to_string(), value)]),
        };
        let carol = Uuid::now_v7();
        add_user(&e, &w, carol, "Carol", ROLE_MEMBER, &[w.team]).await;
        let carol = user_ctx(w.ws, carol);
        refused(apply(&carol, change("body", Value::Str("Mine now".into()))).await);
        ok(apply(&carol, change("resolved_at", Value::Int(5))).await);
        // Versions are the server's to write.
        let forged = versions().await[0].clone();
        let vid = Uuid::now_v7();
        let mut fields = forged.fields.clone();
        fields.insert("id".into(), Value::Id(vid));
        refused(apply(&bob, insert(ModelKind::DocumentVersion, vid, fields)).await);
        // Deleting the document takes what hangs off it.
        ok(apply(
            &ann,
            Op::Delete {
                model: ModelKind::Document,
                id,
            },
        )
        .await);
        assert!(versions().await.is_empty());
        assert!(
            store
                .get(w.ws, ModelKind::DocumentComment, cid)
                .await
                .unwrap()
                .is_none()
        );
    });
}
