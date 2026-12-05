use crate::common;
use bus::{Bus, MemoryBus};
use futures::StreamExt;
use futures::executor::block_on;
use model::*;
use protocol::*;
use std::sync::Arc;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

fn engine() -> (Arc<Engine>, MemStore, MemoryBus) {
    let store = MemStore::new();
    let bus = MemoryBus::new();
    let e = Arc::new(Engine::new(
        Arc::new(store.clone()),
        Arc::new(bus.clone()),
        Arc::new(ManualClock::default()),
    ));
    (e, store, bus)
}

fn insert_issue(w: &World, actor: Uuid, title: &str) -> (Uuid, Transaction) {
    let id = Uuid::now_v7();
    let f = new_issue_fields(w.team, w.states[1], actor, title, &fracindex::first());
    (
        id,
        tx(vec![Op::Insert {
            model: ModelKind::Issue,
            id,
            fields: f,
        }]),
    )
}

#[test]
fn insert_assigns_numbers_and_logs_consecutive_ids() {
    block_on(async {
        let (e, store, _) = engine();
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        let base = store.last_sync_id(w.ws).await.unwrap();
        for i in 0..3 {
            let (id, t) = insert_issue(&w, w.owner, &format!("t{i}"));
            let r = e.mutate(&user_ctx(w.ws, w.owner), t).await.unwrap();
            assert!(
                matches!(r, ServerMsg::Ack { sync_id, .. } if sync_id == base + 1 + i),
                "{r:?}"
            );
            let row = store
                .get(w.ws, ModelKind::Issue, id)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(row.int("number"), i + 1);
        }
        let acts = store.actions(w.ws, 0, i64::MAX, 10_000).await.unwrap();
        for (i, a) in acts.iter().enumerate() {
            assert_eq!(a.sync_id, i as i64 + 1, "ids are consecutive");
        }
    });
}

#[test]
fn idempotent_by_tx_id_and_rejections_are_remembered() {
    block_on(async {
        let (e, store, _) = engine();
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        let (_, t) = insert_issue(&w, w.owner, "once");
        let ctx = user_ctx(w.ws, w.owner);
        let a = e.mutate(&ctx, t.clone()).await.unwrap();
        let before = store.last_sync_id(w.ws).await.unwrap();
        let b = e.mutate(&ctx, t).await.unwrap();
        assert_eq!(a, b);
        assert_eq!(
            store.last_sync_id(w.ws).await.unwrap(),
            before,
            "replay writes nothing"
        );
        // invalid: empty title
        let mut f = new_issue_fields(w.team, w.states[1], w.owner, " ", "a0");
        f.insert("title".into(), Value::Str(" ".into()));
        let bad = tx(vec![Op::Insert {
            model: ModelKind::Issue,
            id: Uuid::now_v7(),
            fields: f,
        }]);
        let r1 = e.mutate(&ctx, bad.clone()).await.unwrap();
        assert!(matches!(r1, ServerMsg::Nack { .. }));
        assert_eq!(e.mutate(&ctx, bad).await.unwrap(), r1);
    });
}

#[test]
fn transaction_is_atomic() {
    block_on(async {
        let (e, store, _) = engine();
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        let (id1, t1) = insert_issue(&w, w.owner, "ok");
        let mut f = new_issue_fields(w.team, w.states[1], w.owner, "bad", "a1");
        f.insert("priority".into(), Value::Int(99));
        let t = tx(vec![
            t1.ops[0].clone(),
            Op::Insert {
                model: ModelKind::Issue,
                id: Uuid::now_v7(),
                fields: f,
            },
        ]);
        let before = store.last_sync_id(w.ws).await.unwrap();
        let r = e.mutate(&user_ctx(w.ws, w.owner), t).await.unwrap();
        assert!(matches!(r, ServerMsg::Nack { .. }));
        assert!(
            store
                .get(w.ws, ModelKind::Issue, id1)
                .await
                .unwrap()
                .is_none(),
            "first op rolled back"
        );
        assert_eq!(store.last_sync_id(w.ws).await.unwrap(), before);
    });
}

#[test]
fn update_diffs_history_and_notifications() {
    block_on(async {
        let (e, store, _) = engine();
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        let bob = Uuid::now_v7();
        add_user(&e, &w, bob, "bob", ROLE_MEMBER, &[w.team]).await;
        let (id, t) = insert_issue(&w, w.owner, "x");
        let ctx = user_ctx(w.ws, w.owner);
        e.mutate(&ctx, t).await.unwrap();
        let mut f = Fields::new();
        f.insert("assignee_id".into(), Value::Id(bob));
        f.insert("priority".into(), Value::Int(1));
        let last = store.last_sync_id(w.ws).await.unwrap();
        e.mutate(
            &ctx,
            tx(vec![Op::Update {
                model: ModelKind::Issue,
                id,
                fields: f.clone(),
            }]),
        )
        .await
        .unwrap();
        let acts = store.actions(w.ws, last, i64::MAX, 100).await.unwrap();
        assert_eq!(acts[0].action, Action::Update);
        assert_eq!(acts[0].data.len(), 2, "only changed fields");
        assert_eq!(
            acts.iter()
                .filter(|a| a.model == ModelKind::IssueHistory)
                .count(),
            2
        );
        let n: Vec<_> = acts
            .iter()
            .filter(|a| a.model == ModelKind::Notification)
            .collect();
        assert_eq!(n.len(), 1);
        assert_eq!(n[0].groups, vec![bob], "notification is private to bob");
        // no-op update logs nothing
        let last = store.last_sync_id(w.ws).await.unwrap();
        e.mutate(
            &ctx,
            tx(vec![Op::Update {
                model: ModelKind::Issue,
                id,
                fields: f,
            }]),
        )
        .await
        .unwrap();
        assert_eq!(store.last_sync_id(w.ws).await.unwrap(), last);
    });
}

#[test]
fn authz_rules() {
    block_on(async {
        let (e, _store, _) = engine();
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        let other_team = Uuid::now_v7();
        let owner = user_ctx(w.ws, w.owner);
        let ops = default_team_ops(other_team, "Design", "DES", 0, &[]);
        assert!(matches!(
            e.mutate(&owner, tx(ops)).await.unwrap(),
            ServerMsg::Ack { .. }
        ));
        let (guest, member, outsider) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
        add_user(&e, &w, guest, "guest", ROLE_GUEST, &[w.team]).await;
        add_user(&e, &w, member, "member", ROLE_MEMBER, &[w.team]).await;
        add_user(&e, &w, outsider, "outsider", ROLE_MEMBER, &[]).await;
        let (iid, t) = insert_issue(&w, w.owner, "secret");
        e.mutate(&owner, t).await.unwrap();

        // guest cannot create issues
        let (_, t) = insert_issue(&w, guest, "g");
        assert!(matches!(
            e.mutate(&user_ctx(w.ws, guest), t).await.unwrap(),
            ServerMsg::Nack { .. }
        ));
        // member of the team can
        let (_, t) = insert_issue(&w, member, "m");
        assert!(matches!(
            e.mutate(&user_ctx(w.ws, member), t).await.unwrap(),
            ServerMsg::Ack { .. }
        ));
        // outsider (no team membership) cannot write into the team
        let (_, t) = insert_issue(&w, outsider, "o");
        assert!(matches!(
            e.mutate(&user_ctx(w.ws, outsider), t).await.unwrap(),
            ServerMsg::Nack { .. }
        ));
        let mut f = Fields::new();
        f.insert("priority".into(), Value::Int(3));
        let upd = tx(vec![Op::Update {
            model: ModelKind::Issue,
            id: iid,
            fields: f,
        }]);
        assert!(matches!(
            e.mutate(&user_ctx(w.ws, outsider), upd).await.unwrap(),
            ServerMsg::Nack { .. }
        ));
        // member cannot create teams or memberships; cannot forge history
        let t = tx(default_team_ops(Uuid::now_v7(), "X", "X", 0, &[]));
        assert!(matches!(
            e.mutate(&user_ctx(w.ws, member), t).await.unwrap(),
            ServerMsg::Nack { .. }
        ));
        // guest may comment
        let cid = Uuid::now_v7();
        let c = Comment {
            id: cid,
            team_id: w.team,
            issue_id: iid,
            author_id: guest,
            body: LoroBytes::default(),
            parent_id: None,
            created_at: 0,
        };
        let r = e
            .mutate(
                &user_ctx(w.ws, guest),
                tx(vec![Op::Insert {
                    model: ModelKind::Comment,
                    id: cid,
                    fields: c.to_fields(),
                }]),
            )
            .await
            .unwrap();
        assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
        // read-only token cannot write
        let ro = AuthCtx {
            scopes: Scopes::READ_ONLY,
            ..user_ctx(w.ws, member)
        };
        let (_, t) = insert_issue(&w, member, "ro");
        assert!(matches!(
            e.mutate(&ro, t).await.unwrap(),
            ServerMsg::Nack { .. }
        ));
        // batch loading respects groups
        let req = BatchRequest {
            keys: vec![BatchKey {
                model: ModelKind::Issue,
                index_key: "team_id".into(),
                value: w.team,
            }],
        };
        assert!(
            e.batch(&user_ctx(w.ws, outsider), &req)
                .await
                .unwrap()
                .is_empty()
        );
        assert!(
            !e.batch(&user_ctx(w.ws, member), &req)
                .await
                .unwrap()
                .is_empty()
        );
        let (_, groups, rows) = e.bootstrap(&user_ctx(w.ws, outsider)).await.unwrap();
        assert!(!groups.contains(&w.team));
        assert!(
            rows.iter().all(|r| r.model != ModelKind::Issue),
            "outsider bootstrap has no team issues"
        );
    });
}

#[test]
fn delete_cascades_and_wins_over_updates() {
    block_on(async {
        let (e, store, _) = engine();
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        let ctx = user_ctx(w.ws, w.owner);
        let (id, t) = insert_issue(&w, w.owner, "gone");
        e.mutate(&ctx, t).await.unwrap();
        let cid = Uuid::now_v7();
        let c = Comment {
            id: cid,
            team_id: w.team,
            issue_id: id,
            author_id: w.owner,
            body: LoroBytes::default(),
            parent_id: None,
            created_at: 0,
        };
        e.mutate(
            &ctx,
            tx(vec![Op::Insert {
                model: ModelKind::Comment,
                id: cid,
                fields: c.to_fields(),
            }]),
        )
        .await
        .unwrap();
        e.mutate(
            &ctx,
            tx(vec![Op::Delete {
                model: ModelKind::Issue,
                id,
            }]),
        )
        .await
        .unwrap();
        assert!(
            store
                .get(w.ws, ModelKind::Comment, cid)
                .await
                .unwrap()
                .is_none()
        );
        let mut f = Fields::new();
        f.insert("priority".into(), Value::Int(2));
        let r = e
            .mutate(
                &ctx,
                tx(vec![Op::Update {
                    model: ModelKind::Issue,
                    id,
                    fields: f,
                }]),
            )
            .await
            .unwrap();
        assert!(
            matches!(r, ServerMsg::Ack { .. }),
            "update on deleted row is a silent no-op"
        );
    });
}

#[test]
fn loro_updates_merge_on_server() {
    block_on(async {
        let (e, store, _) = engine();
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        let ctx = user_ctx(w.ws, w.owner);
        let (id, t) = insert_issue(&w, w.owner, "doc");
        e.mutate(&ctx, t).await.unwrap();
        let (u1, s1) = richtext::edit(&[], 0, 0, "hello");
        e.mutate(
            &ctx,
            tx(vec![Op::LoroUpdate {
                model: ModelKind::Issue,
                id,
                field: "description".into(),
                update: u1,
            }]),
        )
        .await
        .unwrap();
        let (u2, _) = richtext::edit(&s1, 5, 0, " world");
        let (u3, _) = richtext::edit(&s1, 0, 0, ">> ");
        for u in [u2, u3] {
            e.mutate(
                &ctx,
                tx(vec![Op::LoroUpdate {
                    model: ModelKind::Issue,
                    id,
                    field: "description".into(),
                    update: u,
                }]),
            )
            .await
            .unwrap();
        }
        let row = store
            .get(w.ws, ModelKind::Issue, id)
            .await
            .unwrap()
            .unwrap();
        let Some(Value::Bytes(b)) = row.get("description") else {
            panic!()
        };
        let text = richtext::to_plain(b);
        assert!(
            text.contains("hello") && text.contains("world") && text.contains(">>"),
            "{text}"
        );
    });
}

#[test]
fn covering_on_membership_change_and_catch_up_requires_bootstrap() {
    block_on(async {
        let (e, store, bus) = engine();
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        let owner = user_ctx(w.ws, w.owner);
        let bob = Uuid::now_v7();
        add_user(&e, &w, bob, "bob", ROLE_MEMBER, &[]).await;
        let (_, t) = insert_issue(&w, w.owner, "team issue");
        e.mutate(&owner, t).await.unwrap();

        let bob_ctx = user_ctx(w.ws, bob);
        let cursor = store.last_sync_id(w.ws).await.unwrap();
        let mut sub = bus.subscribe(&Engine::subject(w.ws)).await.unwrap();
        let hello = ClientMsg::Hello {
            protocol_version: PROTOCOL_VERSION,
            schema_hash: SCHEMA_HASH,
            last_sync_id: cursor,
            client_id: Uuid::now_v7(),
            token: String::new(),
        };
        let (mut session, welcome) = Session::hello(e.clone(), bob_ctx.clone(), &hello)
            .await
            .unwrap();
        assert!(matches!(welcome.last(), Some(ServerMsg::Live { .. })));
        assert!(!session.groups.contains(&w.team));

        // owner adds bob to the team -> Covering
        let mid = Uuid::now_v7();
        let m = Membership {
            id: mid,
            user_id: bob,
            team_id: Some(w.team),
            role: ROLE_MEMBER,
        };
        e.mutate(
            &owner,
            tx(vec![Op::Insert {
                model: ModelKind::Membership,
                id: mid,
                fields: m.to_fields(),
            }]),
        )
        .await
        .unwrap();
        let pkt: Packet = e.codec.decode(&sub.next().await.unwrap()).unwrap();
        assert!(pkt.actions.iter().any(|a| a.action == Action::Covering));
        let out = session.on_bus(pkt).await;
        let snap = out
            .iter()
            .find_map(|m| {
                if let ServerMsg::GroupSnapshot { group, rows, .. } = m {
                    Some((group, rows))
                } else {
                    None
                }
            })
            .expect("partial bootstrap of gained group");
        assert_eq!(*snap.0, w.team);
        assert!(snap.1.iter().any(|r| r.model == ModelKind::Issue));
        assert!(session.groups.contains(&w.team));

        // a client that was offline across the covering action must re-bootstrap
        let hello = ClientMsg::Hello {
            protocol_version: PROTOCOL_VERSION,
            schema_hash: SCHEMA_HASH,
            last_sync_id: cursor,
            client_id: Uuid::now_v7(),
            token: String::new(),
        };
        let err = Session::hello(e.clone(), bob_ctx.clone(), &hello)
            .await
            .err()
            .unwrap();
        assert!(matches!(
            err[0],
            ServerMsg::Reject {
                reason: RejectReason::NeedBootstrap,
                ..
            }
        ));

        // removing bob purges: Covering with `lost`
        e.mutate(
            &owner,
            tx(vec![Op::Delete {
                model: ModelKind::Membership,
                id: mid,
            }]),
        )
        .await
        .unwrap();
        let pkt: Packet = e.codec.decode(&sub.next().await.unwrap()).unwrap();
        let _ = session.on_bus(pkt).await;
        assert!(!session.groups.contains(&w.team));
        // bad handshake
        let bad = ClientMsg::Hello {
            protocol_version: 99,
            schema_hash: SCHEMA_HASH,
            last_sync_id: 0,
            client_id: Uuid::nil(),
            token: String::new(),
        };
        assert!(
            Session::hello(e.clone(), bob_ctx.clone(), &bad)
                .await
                .is_err()
        );
        let bad = ClientMsg::Hello {
            protocol_version: PROTOCOL_VERSION,
            schema_hash: 1,
            last_sync_id: 0,
            client_id: Uuid::nil(),
            token: String::new(),
        };
        assert!(Session::hello(e.clone(), bob_ctx, &bad).await.is_err());
    });
}

#[test]
fn gap_is_filled_and_duplicates_dropped() {
    block_on(async {
        let (e, store, bus) = engine();
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        let owner = user_ctx(w.ws, w.owner);
        let cursor = store.last_sync_id(w.ws).await.unwrap();
        let mut sub = bus.subscribe(&Engine::subject(w.ws)).await.unwrap();
        let hello = ClientMsg::Hello {
            protocol_version: PROTOCOL_VERSION,
            schema_hash: SCHEMA_HASH,
            last_sync_id: cursor,
            client_id: Uuid::now_v7(),
            token: String::new(),
        };
        let (mut s, _) = Session::hello(e.clone(), owner.clone(), &hello)
            .await
            .unwrap();
        let mut pkts = vec![];
        for i in 0..3 {
            let (_, t) = insert_issue(&w, w.owner, &format!("i{i}"));
            e.mutate(&owner, t).await.unwrap();
            pkts.push(
                e.codec
                    .decode::<Packet>(&sub.next().await.unwrap())
                    .unwrap(),
            );
        }
        // lose packet 0, deliver 1 -> server session repairs from the log
        let out = s.on_bus(pkts[1].clone()).await;
        let n: usize = out
            .iter()
            .map(|m| {
                if let ServerMsg::Delta(p) = m {
                    p.actions
                        .iter()
                        .filter(|a| a.model == ModelKind::Issue)
                        .count()
                } else {
                    0
                }
            })
            .sum();
        assert_eq!(n, 2, "hole filled");
        assert!(
            s.on_bus(pkts[1].clone()).await.is_empty(),
            "duplicate dropped"
        );
        assert!(s.on_bus(pkts[0].clone()).await.is_empty(), "stale dropped");
        assert!(!s.on_bus(pkts[2].clone()).await.is_empty());
    });
}

#[test]
fn group_commit_batch_semantics_memory() {
    block_on(async {
        let (e, store, bus) = engine();
        common::batch_scenario(e, Arc::new(store), bus).await;
    });
}

#[test]
fn group_commit_same_row_memory() {
    block_on(async {
        let (e, store, _) = engine();
        common::batch_same_row_scenario(e, Arc::new(store)).await;
    });
}

/// The same scenario with a Tokio runtime: the leader runs as a spawned task.
#[tokio::test]
async fn group_commit_batch_semantics_memory_spawned_leader() {
    let (e, store, bus) = engine();
    common::batch_scenario(e, Arc::new(store), bus).await;
}
