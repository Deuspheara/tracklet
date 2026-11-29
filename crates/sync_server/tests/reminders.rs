//! Reminders: delivered once when due, to their user only, and silent when removed.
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
fn a_due_reminder_notifies_once_and_a_removed_one_never() {
    block_on(async {
        let store = MemStore::new();
        let clock = Arc::new(ManualClock::default());
        let e = Engine::new(
            Arc::new(store.clone()),
            Arc::new(MemoryBus::new()),
            clock.clone(),
        );
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        let ctx = user_ctx(w.ws, w.owner);
        clock.0.store(1_000_000, Ordering::SeqCst);
        let issues = [Uuid::now_v7(), Uuid::now_v7()];
        let create = |(n, id): (usize, &Uuid)| {
            let mut fields =
                new_issue_fields(w.team, w.states[0], w.owner, "title", &format!("a{n}"));
            fields.insert("id".into(), Value::Id(*id));
            Op::Insert {
                model: ModelKind::Issue,
                id: *id,
                fields,
            }
        };
        let ops: Vec<Op> = issues.iter().enumerate().map(create).collect();
        e.mutate(&ctx, tx(ops)).await.unwrap();
        let reminder = |issue: Uuid, user: Uuid, due_at: i64| {
            let id = reminder_id(user, issue);
            let row = Reminder {
                id,
                user_id: user,
                issue_id: issue,
                due_at,
                queue_id: w.ws,
                created_at: 0,
            };
            Op::Insert {
                model: ModelKind::Reminder,
                id,
                fields: row.to_fields(),
            }
        };
        // Nobody sets one for someone else.
        let other = e
            .mutate(
                &ctx,
                tx(vec![reminder(issues[0], Uuid::now_v7(), 2_000_000)]),
            )
            .await
            .unwrap();
        assert!(matches!(other, ServerMsg::Nack { .. }), "{other:?}");
        for issue in issues {
            let r = e
                .mutate(&ctx, tx(vec![reminder(issue, w.owner, 2_000_000)]))
                .await
                .unwrap();
            assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
        }
        let removed = Op::Delete {
            model: ModelKind::Reminder,
            id: reminder_id(w.owner, issues[1]),
        };
        e.mutate(&ctx, tx(vec![removed])).await.unwrap();
        assert_eq!(e.run_reminders(w.ws).await.unwrap(), 0, "not yet");
        clock.0.store(2_000_001, Ordering::SeqCst);
        assert_eq!(e.run_reminders(w.ws).await.unwrap(), 1);
        assert_eq!(e.run_reminders(w.ws).await.unwrap(), 0, "once");
        let notes = store
            .by_index(w.ws, ModelKind::Notification, "user_id", w.owner)
            .await
            .unwrap();
        let reminded: Vec<_> = notes
            .iter()
            .filter(|n| n.int("kind") == NOTIFICATION_REMINDER)
            .map(|n| n.id_field("issue_id"))
            .collect();
        assert_eq!(reminded, [Some(issues[0])]);
    });
}
