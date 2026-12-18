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

#[test]
fn a_creation_time_is_the_devices_within_what_the_server_can_date() {
    block_on(async {
        let store = MemStore::new();
        let clock = Arc::new(ManualClock::default());
        let e = Engine::new(
            Arc::new(store.clone()),
            Arc::new(MemoryBus::new()),
            clock.clone(),
        );
        let now = 20_000 * DAY;
        clock.0.store(now, Ordering::SeqCst);
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        let ctx = user_ctx(w.ws, w.owner);
        // (sent, kept). Work made offline, long ago or by a clock a little fast, stays as sent.
        for (sent, kept) in [
            (now - 400 * DAY, now - 400 * DAY),
            (now + DAY / 2, now + DAY / 2),
            (0, 0),
            (i64::MIN, 0),
            (-4_000_000_000_000_000, 0),
            (i64::MAX, now + DAY),
        ] {
            let id = Uuid::now_v7();
            let mut fields = new_issue_fields(w.team, w.states[0], w.owner, "offline", "a0");
            fields.insert("created_at".into(), Value::Int(sent));
            let r = e
                .mutate(
                    &ctx,
                    tx(vec![Op::Insert {
                        model: ModelKind::Issue,
                        id,
                        fields,
                    }]),
                )
                .await
                .unwrap();
            assert!(matches!(r, ServerMsg::Ack { .. }), "{sent}: {r:?}");
            let row = store.get(w.ws, ModelKind::Issue, id).await.unwrap();
            let at = row.expect("written").int("created_at");
            // The test clock moves a millisecond at each reading.
            assert!((kept..kept + 1000).contains(&at), "{sent} was kept as {at}");
        }
    });
}

/// Rules written before dates were bounded are still in databases.
#[test]
fn a_stored_rule_with_far_dates_is_passed_over_quickly() {
    block_on(async {
        let store = MemStore::new();
        let clock = Arc::new(ManualClock::default());
        let e = Engine::new(
            Arc::new(store.clone()),
            Arc::new(MemoryBus::new()),
            clock.clone(),
        );
        clock.0.store(20_000 * DAY, Ordering::SeqCst);
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        let mut write = store.begin(w.ws).await.unwrap();
        for (anchor, last_due) in [(i64::MIN, i64::MIN), (i64::MAX, 0), (0, i64::MIN)] {
            let rule = RecurringIssue {
                id: Uuid::now_v7(),
                team_id: w.team,
                title: "old".into(),
                description: String::new(),
                priority: 0,
                assignee_id: None,
                label_ids: vec![],
                project_id: None,
                estimate: None,
                unit: RECUR_MONTH,
                every: 1,
                anchor,
                last_due,
                creator_id: w.owner,
                created_at: i64::MIN,
            };
            let row = Row::new(ModelKind::RecurringIssue, rule.id, rule.to_fields());
            write.put(row).await.unwrap();
        }
        write.commit().await.unwrap();
        let started = std::time::Instant::now();
        assert_eq!(e.run_recurrences(w.ws).await.unwrap(), 3);
        assert_eq!(
            e.run_recurrences(w.ws).await.unwrap(),
            0,
            "moved past today"
        );
        assert!(started.elapsed() < std::time::Duration::from_secs(10));
    });
}

/// What is told before is what happens: walking the days, the issue appears on the day said,
/// with the due date said, and asking has moved nothing on.
#[test]
fn a_preview_names_the_day_and_due_date_of_the_issue_then_filed() {
    block_on(async {
        let start = 20_000;
        // (unit, every, anchor, last due), around the day of asking.
        for (unit, every, anchor, last_due) in [
            (RECUR_DAY, 1, start, start),
            (RECUR_DAY, 3, start - 10, start - 10),
            (RECUR_WEEK, 1, start + 2, start + 2),
            (RECUR_WEEK, 2, start - 1, start - 1),
            (RECUR_MONTH, 1, start - 40, start - 9),
            (RECUR_YEAR, 1, start, start),
        ] {
            let store = MemStore::new();
            let clock = Arc::new(ManualClock::default());
            let e = Engine::new(
                Arc::new(store.clone()),
                Arc::new(MemoryBus::new()),
                clock.clone(),
            );
            clock.0.store(start * DAY, Ordering::SeqCst);
            let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
            let id = Uuid::now_v7();
            let rule = RecurringIssue {
                id,
                team_id: w.team,
                title: "Rotate the keys".into(),
                description: String::new(),
                priority: 0,
                assignee_id: None,
                label_ids: vec![],
                project_id: None,
                estimate: None,
                unit,
                every,
                anchor,
                last_due,
                creator_id: w.owner,
                created_at: 0,
            };
            let insert = Op::Insert {
                model: ModelKind::RecurringIssue,
                id,
                fields: rule.to_fields(),
            };
            let r = e
                .mutate(&user_ctx(w.ws, w.owner), tx(vec![insert]))
                .await
                .unwrap();
            assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");

            let next = e
                .preview_recurrence(w.ws, &rule)
                .await
                .unwrap()
                .expect("something to file");
            assert!(next.created_on >= start, "{next:?}");
            let kept = store.get(w.ws, ModelKind::RecurringIssue, id).await;
            assert_eq!(kept.unwrap().unwrap().int("last_due"), last_due);

            let case = (unit, every, anchor, last_due);
            for day in start..next.created_on {
                clock.0.store(day * DAY, Ordering::SeqCst);
                assert_eq!(e.run_recurrences(w.ws).await.unwrap(), 0, "{case:?} {day}");
            }
            clock.0.store(next.created_on * DAY, Ordering::SeqCst);
            assert_eq!(e.run_recurrences(w.ws).await.unwrap(), 1, "{case:?}");
            let issue = recurrence_issue_id(id, next.due_date);
            let filed = store.get(w.ws, ModelKind::Issue, issue).await.unwrap();
            let filed = filed.expect("due on the date told");
            assert_eq!(filed.get("due_date"), Some(&Value::Int(next.due_date)));

            // A team without a status can be given nothing.
            let mut nowhere = rule.clone();
            nowhere.team_id = Uuid::now_v7();
            let none = e.preview_recurrence(w.ws, &nowhere).await.unwrap();
            assert!(none.is_none(), "{none:?}");
        }
    });
}
