//! `TeamEstimate` (per-team estimate scale): admin only, validated, removed with its team.
use bus::MemoryBus;
use futures::executor::block_on;
use model::*;
use protocol::*;
use std::sync::Arc;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

fn ins(t: &TeamEstimate) -> Transaction {
    tx(vec![Op::Insert {
        model: ModelKind::TeamEstimate,
        id: t.id,
        fields: t.to_fields(),
    }])
}

fn is_ack(m: &ServerMsg) -> bool {
    matches!(m, ServerMsg::Ack { .. })
}

#[test]
fn estimate_scale_is_admin_only_validated_and_cascades_with_the_team() {
    block_on(async {
        let store = MemStore::new();
        let e = Arc::new(Engine::new(
            Arc::new(store.clone()),
            Arc::new(MemoryBus::new()),
            Arc::new(ManualClock::default()),
        ));
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        let owner = user_ctx(w.ws, w.owner);
        let member = Uuid::now_v7();
        add_user(&e, &w, member, "mel", ROLE_MEMBER, &[w.team]).await;
        // A team without workflow states, so it can be deleted below.
        let team = Uuid::now_v7();
        let t = Team {
            id: team,
            name: "Temp".into(),
            key: "TMP".into(),
            created_at: 0,
        };
        let added = e
            .mutate(
                &owner,
                tx(vec![Op::Insert {
                    model: ModelKind::Team,
                    id: team,
                    fields: t.to_fields(),
                }]),
            )
            .await
            .unwrap();
        assert!(is_ack(&added), "{added:?}");
        let row = |scale| TeamEstimate {
            id: team_estimate_id(team),
            team_id: team,
            scale,
        };
        let denied = e
            .mutate(&user_ctx(w.ws, member), ins(&row(ESTIMATE_LINEAR)))
            .await;
        assert!(!denied.is_ok_and(|m| is_ack(&m)), "members cannot set it");
        let bad = e.mutate(&owner, ins(&row(9))).await;
        assert!(!bad.is_ok_and(|m| is_ack(&m)), "unknown scale");
        let ok = e.mutate(&owner, ins(&row(ESTIMATE_TSHIRT))).await.unwrap();
        assert!(is_ack(&ok), "{ok:?}");
        let (_, rows) = store.snapshot(w.ws, &[team]).await.unwrap();
        let stored = rows
            .iter()
            .find(|r| r.model == ModelKind::TeamEstimate)
            .and_then(|r| r.to_entity::<TeamEstimate>())
            .expect("stored in the team group");
        assert_eq!(stored.scale, ESTIMATE_TSHIRT);
        let deleted = e
            .mutate(
                &owner,
                tx(vec![Op::Delete {
                    model: ModelKind::Team,
                    id: team,
                }]),
            )
            .await
            .unwrap();
        assert!(is_ack(&deleted), "{deleted:?}");
        let (_, rows) = store.snapshot(w.ws, &[team]).await.unwrap();
        assert!(rows.iter().all(|r| r.model != ModelKind::TeamEstimate));
    });
}
