//! A cycle rule tried beforehand: a sub-team that inherits cycles is planned as the Mac's job
//! plans it, whatever is typed, and another team's rule changes nothing.
use bus::MemoryBus;
use futures::executor::block_on;
use model::cycle_plan::Rule;
use model::*;
use protocol::*;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

const DAY: i64 = 86_400_000;

#[test]
fn a_sub_team_that_inherits_cycles_follows_its_parents_saved_rule() {
    block_on(async {
        let store = MemStore::new();
        let clock = Arc::new(ManualClock::default());
        let e = Engine::new(
            Arc::new(store.clone()),
            Arc::new(MemoryBus::new()),
            clock.clone(),
        );
        let today = 20_000;
        clock.0.store(today * DAY, Ordering::SeqCst);
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        let ctx = user_ctx(w.ws, w.owner);
        let sub = Uuid::now_v7();
        let ops = default_team_ops(sub, "Under", "UND", 1, &[w.owner]);
        let r = e.mutate(&ctx, tx(ops)).await.unwrap();
        assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
        let profile = TeamProfile {
            id: team_profile_id(sub),
            team_id: sub,
            parent_id: Some(w.team),
            inherits: INHERIT_CYCLES,
            icon: String::new(),
            color: String::new(),
        };
        let r = e
            .mutate(
                &ctx,
                tx(vec![Op::Insert {
                    model: ModelKind::TeamProfile,
                    id: profile.id,
                    fields: profile.to_fields(),
                }]),
            )
            .await
            .unwrap();
        assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
        let typed = Rule {
            team: sub,
            cadence_weeks: 1,
            auto_start: true,
            cooldown_days: 0,
            rollover: true,
        };
        // The parent has no rule: the job does nothing for the sub-team.
        let (due, _) = e.preview_cycles(w.ws, sub, typed).await.unwrap().unwrap();
        assert!(due.is_empty(), "{due:?}");

        // Its own team's rule creates, two weeks at a time from today.
        let own = Rule {
            team: w.team,
            cadence_weeks: 2,
            ..typed
        };
        let (due, _) = e.preview_cycles(w.ws, w.team, own).await.unwrap().unwrap();
        let days: Vec<_> = due.new_cycles.iter().map(|c| (c.starts, c.ends)).collect();
        assert_eq!(
            days,
            [(today, today + 13), (today + 14, today + 27)],
            "{due:?}"
        );

        // Once the parent's rule is saved, the sub-team's unfinished issues move with the
        // parent's, into its copy of the current cycle, and no cycle is made for it.
        let insert = |model, id, fields: Fields| Op::Insert { model, id, fields };
        let rule = CycleRule {
            id: cycle_rule_id(w.team),
            team_id: w.team,
            cadence_weeks: 2,
            auto_start: true,
            cooldown_days: 0,
            rollover: true,
        };
        let mut ops = vec![insert(ModelKind::CycleRule, rule.id, rule.to_fields())];
        for (number, starts) in [(1, today - 14), (2, today)] {
            let id = cycle_id(w.team, number);
            let cycle = Cycle {
                id,
                team_id: w.team,
                number,
                name: format!("Cycle {number}"),
                starts_at: starts,
                ends_at: starts + 13,
            };
            ops.push(insert(ModelKind::Cycle, id, cycle.to_fields()));
        }
        let r = e.mutate(&ctx, tx(ops)).await.unwrap();
        assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
        let mut read = store.begin(w.ws).await.unwrap();
        let rows = read
            .of_kinds(&[ModelKind::Cycle, ModelKind::WorkflowState])
            .await
            .unwrap();
        drop(read);
        let ours = |model, field: &str, value| {
            rows.iter()
                .find(|r| {
                    r.model == model && r.id_field("team_id") == Some(sub) && r.int(field) == value
                })
                .unwrap()
                .id
        };
        let ended = ours(ModelKind::Cycle, "starts_at", today - 14);
        let current = ours(ModelKind::Cycle, "starts_at", today);
        let todo = ours(ModelKind::WorkflowState, "kind", STATE_TODO);
        let issue = Uuid::now_v7();
        let mut fields = new_issue_fields(sub, todo, w.owner, "left over", "a0");
        fields.insert("cycle_id".into(), Value::Id(ended));
        let r = e
            .mutate(&ctx, tx(vec![insert(ModelKind::Issue, issue, fields)]))
            .await
            .unwrap();
        assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");

        let (due, _) = e.preview_cycles(w.ws, sub, typed).await.unwrap().unwrap();
        assert!(due.new_cycles.is_empty(), "{due:?}");
        assert_eq!(due.moves, [(issue, current)]);

        // A team with members but no admin is run by no one's Mac; neither is a sub-team whose admin is not
        // in the parent its cycles come from.
        let (lone, under) = (Uuid::now_v7(), Uuid::now_v7());
        let mut ops = default_team_ops(lone, "Lone", "LON", 2, &[]);
        ops.extend(default_team_ops(under, "Below", "BEL", 3, &[w.owner]));
        let r = e.mutate(&ctx, tx(ops)).await.unwrap();
        assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
        add_user(&e, &w, Uuid::now_v7(), "ordinary", ROLE_MEMBER, &[lone]).await;
        let profile = TeamProfile {
            id: team_profile_id(under),
            team_id: under,
            parent_id: Some(lone),
            inherits: INHERIT_CYCLES,
            icon: String::new(),
            color: String::new(),
        };
        let op = insert(ModelKind::TeamProfile, profile.id, profile.to_fields());
        let r = e.mutate(&ctx, tx(vec![op])).await.unwrap();
        assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
        for team in [lone, under] {
            let typed = Rule { team, ..typed };
            let none = e.preview_cycles(w.ws, team, typed).await.unwrap();
            assert!(none.is_none(), "{none:?}");
        }
    });
}
