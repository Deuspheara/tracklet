//! Wave D entities (milestones, project updates, cycle rules, notification state): authz and cascades.
use crate::common;
use bus::MemoryBus;
use futures::executor::block_on;
use model::*;
use protocol::*;
use std::sync::Arc;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

fn engine() -> (Arc<Engine>, MemStore) {
    let store = MemStore::new();
    let e = Arc::new(Engine::new(
        Arc::new(store.clone()),
        Arc::new(MemoryBus::new()),
        Arc::new(ManualClock::default()),
    ));
    (e, store)
}

fn ins<E: Entity>(e: &E, kind: ModelKind) -> Transaction {
    tx(vec![Op::Insert {
        model: kind,
        id: e.id(),
        fields: e.to_fields(),
    }])
}

fn project(id: Uuid) -> Project {
    Project {
        id,
        name: "P".into(),
        summary: String::new(),
        state: 1,
        lead_id: None,
        start_date: None,
        target_date: None,
        color: "#fff".into(),
        archived_at: None,
    }
}

fn milestone(id: Uuid, project_id: Uuid) -> Milestone {
    Milestone {
        id,
        project_id,
        name: "M1".into(),
        description: None,
        target_date: None,
        sort_key: fracindex::first(),
        completed_at: None,
    }
}

fn is_ack(m: &ServerMsg) -> bool {
    matches!(m, ServerMsg::Ack { .. })
}

#[test]
fn milestones_cascade_with_project_and_issue_links_with_issue() {
    block_on(async {
        let (e, store) = engine();
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        let ctx = user_ctx(w.ws, w.owner);
        let (pid, mid) = (Uuid::now_v7(), Uuid::now_v7());
        assert!(is_ack(
            &e.mutate(&ctx, ins(&project(pid), ModelKind::Project))
                .await
                .unwrap()
        ));
        assert!(is_ack(
            &e.mutate(&ctx, ins(&milestone(mid, pid), ModelKind::Milestone))
                .await
                .unwrap()
        ));
        let iid = Uuid::now_v7();
        let f = new_issue_fields(w.team, w.states[1], w.owner, "x", &fracindex::first());
        e.mutate(
            &ctx,
            tx(vec![Op::Insert {
                model: ModelKind::Issue,
                id: iid,
                fields: f,
            }]),
        )
        .await
        .unwrap();
        let link = IssueMilestone {
            id: issue_milestone_id(iid),
            team_id: w.team,
            issue_id: iid,
            milestone_id: Some(mid),
        };
        assert!(is_ack(
            &e.mutate(&ctx, ins(&link, ModelKind::IssueMilestone))
                .await
                .unwrap()
        ));
        // Deleting the milestone detaches the link (OptId) instead of rejecting.
        let r = e
            .mutate(
                &ctx,
                tx(vec![Op::Delete {
                    model: ModelKind::Milestone,
                    id: mid,
                }]),
            )
            .await
            .unwrap();
        assert!(is_ack(&r));
        let row = store
            .get(w.ws, ModelKind::IssueMilestone, link.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(row.id_field("milestone_id"), None);
        // Deleting the issue removes its link.
        e.mutate(
            &ctx,
            tx(vec![Op::Delete {
                model: ModelKind::Issue,
                id: iid,
            }]),
        )
        .await
        .unwrap();
        assert!(
            store
                .get(w.ws, ModelKind::IssueMilestone, link.id)
                .await
                .unwrap()
                .is_none()
        );
        // Deleting the project cascades milestones.
        let m2 = Uuid::now_v7();
        e.mutate(&ctx, ins(&milestone(m2, pid), ModelKind::Milestone))
            .await
            .unwrap();
        e.mutate(
            &ctx,
            tx(vec![Op::Delete {
                model: ModelKind::Project,
                id: pid,
            }]),
        )
        .await
        .unwrap();
        assert!(
            store
                .get(w.ws, ModelKind::Milestone, m2)
                .await
                .unwrap()
                .is_none()
        );
    });
}

#[test]
fn authz_for_wave_d_entities() {
    block_on(async {
        let (e, store) = engine();
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        let owner = user_ctx(w.ws, w.owner);
        let (guest, member, other) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
        add_user(&e, &w, guest, "guest", ROLE_GUEST, &[w.team]).await;
        add_user(&e, &w, member, "member", ROLE_MEMBER, &[w.team]).await;
        add_user(&e, &w, other, "other", ROLE_MEMBER, &[w.team]).await;
        let pid = Uuid::now_v7();
        e.mutate(&owner, ins(&project(pid), ModelKind::Project))
            .await
            .unwrap();

        // Guests cannot create milestones, members can.
        let m = milestone(Uuid::now_v7(), pid);
        let r = e
            .mutate(&user_ctx(w.ws, guest), ins(&m, ModelKind::Milestone))
            .await
            .unwrap();
        assert!(!is_ack(&r));
        let r = e
            .mutate(&user_ctx(w.ws, member), ins(&m, ModelKind::Milestone))
            .await
            .unwrap();
        assert!(is_ack(&r));

        // Project updates: author must be the actor; only the author edits.
        let upd = ProjectUpdate {
            id: Uuid::now_v7(),
            project_id: pid,
            author_id: member,
            health: 1,
            body: "On track".into(),
            created_at: 1,
        };
        let r = e
            .mutate(&user_ctx(w.ws, other), ins(&upd, ModelKind::ProjectUpdate))
            .await
            .unwrap();
        assert!(!is_ack(&r), "cannot post as someone else");
        let r = e
            .mutate(&user_ctx(w.ws, member), ins(&upd, ModelKind::ProjectUpdate))
            .await
            .unwrap();
        assert!(is_ack(&r));
        let mut f = Fields::new();
        f.insert("body".into(), Value::Str("hijack".into()));
        let r = e
            .mutate(
                &user_ctx(w.ws, other),
                tx(vec![Op::Update {
                    model: ModelKind::ProjectUpdate,
                    id: upd.id,
                    fields: f,
                }]),
            )
            .await
            .unwrap();
        assert!(!is_ack(&r));

        // Cycle rules are admin only.
        let rule = CycleRule {
            id: cycle_rule_id(w.team),
            team_id: w.team,
            cadence_weeks: 2,
            auto_start: true,
            cooldown_days: 0,
            rollover: true,
        };
        let r = e
            .mutate(&user_ctx(w.ws, member), ins(&rule, ModelKind::CycleRule))
            .await
            .unwrap();
        assert!(!is_ack(&r));
        let r = e
            .mutate(&owner, ins(&rule, ModelKind::CycleRule))
            .await
            .unwrap();
        assert!(is_ack(&r));

        // Notification state belongs to its user, who must own the notification.
        let (_, mut assigned) = common::insert_issue(&w, w.owner, "for member");
        if let Op::Insert { fields, .. } = &mut assigned.ops[0] {
            fields.insert("assignee_id".into(), Value::Id(member));
        }
        assert!(is_ack(&e.mutate(&owner, assigned).await.unwrap()));
        let notification = store
            .by_index(w.ws, ModelKind::Notification, "user_id", member)
            .await
            .unwrap()[0]
            .id;
        let st = NotificationState {
            id: notification_state_id(notification),
            user_id: member,
            notification_id: notification,
            snoozed_until: Some(5),
            archived_at: None,
        };
        let r = e
            .mutate(
                &user_ctx(w.ws, other),
                ins(&st, ModelKind::NotificationState),
            )
            .await
            .unwrap();
        assert!(!is_ack(&r));
        let r = e
            .mutate(
                &user_ctx(w.ws, member),
                ins(&st, ModelKind::NotificationState),
            )
            .await
            .unwrap();
        assert!(is_ack(&r));
    });
}
