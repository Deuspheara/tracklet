//! Recurring issues: when the server files the next one, and what it carries.
use bus::MemoryBus;
use futures::executor::block_on;
use model::*;
use protocol::*;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

const DAY: i64 = 86_400_000;

#[test]
fn the_next_issue_is_filed_once_the_due_date_has_passed() {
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
        let start = 20_000;
        clock.0.store(start * DAY, Ordering::SeqCst);
        let id = Uuid::now_v7();
        let gone = Uuid::now_v7();
        let rule = RecurringIssue {
            id,
            team_id: w.team,
            title: "Rotate the keys".into(),
            description: "- [ ] production".into(),
            priority: 2,
            assignee_id: Some(w.owner),
            label_ids: vec![gone],
            project_id: None,
            estimate: None,
            unit: RECUR_WEEK,
            every: 1,
            anchor: start + 2,
            last_due: start + 2,
            creator_id: w.owner,
            created_at: start * DAY,
        };
        let mut fields = rule.to_fields();
        // A label that never existed is refused when writing the rule.
        let insert = |fields: Fields| Op::Insert {
            model: ModelKind::RecurringIssue,
            id,
            fields,
        };
        let r = e
            .mutate(&ctx, tx(vec![insert(fields.clone())]))
            .await
            .unwrap();
        assert!(matches!(r, ServerMsg::Nack { .. }), "{r:?}");
        fields.insert("label_ids".into(), Value::Ids(vec![]));
        let r = e.mutate(&ctx, tx(vec![insert(fields)])).await.unwrap();
        assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");

        // On its due day the latest occurrence is still current.
        clock.0.store((start + 2) * DAY, Ordering::SeqCst);
        assert_eq!(e.run_recurrences(w.ws).await.unwrap(), 0);
        clock.0.store((start + 3) * DAY, Ordering::SeqCst);
        assert_eq!(e.run_recurrences(w.ws).await.unwrap(), 1);
        assert_eq!(e.run_recurrences(w.ws).await.unwrap(), 0, "only once");
        let issue = |due: i64| recurrence_issue_id(id, due);
        let filed = store
            .get(w.ws, ModelKind::Issue, issue(start + 9))
            .await
            .unwrap()
            .expect("filed");
        assert_eq!(filed.str("title"), "Rotate the keys");
        assert_eq!(filed.get("due_date"), Some(&Value::Int(start + 9)));
        assert_eq!(filed.id_field("assignee_id"), Some(w.owner));
        assert!(filed.int("number") > 0);

        // A server away for three weeks files one, not three.
        clock.0.store((start + 31) * DAY, Ordering::SeqCst);
        assert_eq!(e.run_recurrences(w.ws).await.unwrap(), 1);
        for (due, there) in [(16, false), (23, false), (30, false), (37, true)] {
            let row = store
                .get(w.ws, ModelKind::Issue, issue(start + due))
                .await
                .unwrap();
            assert_eq!(row.is_some(), there, "due {due}");
        }
        // Stopping the recurrence keeps what it filed.
        e.mutate(
            &ctx,
            tx(vec![Op::Delete {
                model: ModelKind::RecurringIssue,
                id,
            }]),
        )
        .await
        .unwrap();
        clock.0.store((start + 90) * DAY, Ordering::SeqCst);
        assert_eq!(e.run_recurrences(w.ws).await.unwrap(), 0);
        let kept = store.get(w.ws, ModelKind::Issue, issue(start + 9)).await;
        assert!(kept.unwrap().is_some());
    });
}
