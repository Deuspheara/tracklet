//! Clients that saw broken rows converge on the repaired ones from the log alone.
use futures::executor::block_on;
use model::*;
use protocol::*;
use std::sync::Arc;
use sync_client::ClientCore;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

#[test]
fn a_client_that_held_broken_rows_ends_like_a_fresh_one() {
    block_on(async {
        let store = MemStore::new();
        let e = Engine::new(
            Arc::new(store.clone()),
            Arc::new(bus::NullBus),
            Arc::new(ManualClock::default()),
        );
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        let team_b = Uuid::now_v7();
        let ops = default_team_ops(team_b, "Open", "OPN", 0, &[]);
        e.mutate(&system_ctx(w.ws, w.owner), tx(ops)).await.unwrap();
        let eve = Uuid::now_v7();
        add_user(&e, &w, eve, "eve", ROLE_MEMBER, &[team_b]).await;
        let issue = Uuid::now_v7();
        let fields = new_issue_fields(w.team, w.states[1], w.owner, "secret", "a0");
        let model = ModelKind::Issue;
        let op = Op::Insert {
            model,
            id: issue,
            fields,
        };
        e.mutate(&user_ctx(w.ws, w.owner), tx(vec![op]))
            .await
            .unwrap();

        // Planted: eve's comment on the secret issue, shown to her team; one misfiled there.
        let comment = |author| {
            let id = Uuid::now_v7();
            let c = Comment {
                id,
                team_id: team_b,
                issue_id: issue,
                author_id: author,
                body: LoroBytes(richtext::from_plain("hi")),
                parent_id: None,
                created_at: 0,
            };
            let mut r = Row::new(ModelKind::Comment, id, c.to_fields());
            r.groups = vec![team_b];
            r
        };
        let (planted, misfiled) = (comment(eve), comment(w.owner));
        let mut t = store.begin(w.ws).await.unwrap();
        t.lock().await.unwrap();
        t.put(planted.clone()).await.unwrap();
        t.put(misfiled.clone()).await.unwrap();
        t.commit().await.unwrap();

        let mut clients = vec![];
        for user in [w.owner, eve] {
            let (sid, groups, rows) = e.bootstrap(&user_ctx(w.ws, user)).await.unwrap();
            let mut c = ClientCore::new(w.ws, user, Uuid::now_v7());
            c.install_bootstrap(sid, groups, rows);
            clients.push(c);
        }
        assert!(
            clients[1]
                .pool
                .get(ModelKind::Comment, planted.id)
                .is_some()
        );

        let report = e.repair_integrity(w.ws, true).await.unwrap();
        assert_eq!(report.findings.len(), 2);
        let last = store.last_sync_id(w.ws).await.unwrap();
        for mut c in clients {
            let ctx = user_ctx(w.ws, c.user_id);
            let groups = c.groups.clone();
            for p in e.range(&ctx, &groups, c.cursor, last).await.unwrap() {
                c.on_server(ServerMsg::Delta(p), 0);
            }
            let (_, _, mut fresh) = e.bootstrap(&ctx).await.unwrap();
            fresh.sort_by_key(|r| (r.model, r.id));
            assert_eq!(c.cursor, last);
            assert_eq!(c.pool.dump(), fresh);
        }
    });
}
