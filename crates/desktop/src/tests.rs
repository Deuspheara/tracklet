//! UI flow tests on GPUI's `TestAppContext`: keyboard-driven flows against a pre-seeded object pool
//! (no network: the runtime points at a closed port and stays offline).
use crate::app::*;
use crate::data::View;
use gpui::{TestAppContext, VisualTestContext};
use model::Entity as _;
use model::*;
use protocol::{ServerMsg, Transaction};
use store_sqlite::SqliteStore;
use sync_client::runtime::{RuntimeConfig, SyncHandle};
use uuid::Uuid;
use web_time::Instant;

mod a11y_tests;
mod activity_tests;
mod agent_actions_tests;
mod agent_chat_tests;
mod agent_tests;
mod archive_tests;
mod auth_typing_tests;
mod block_tests;
mod board_move_tests;
mod board_tests;
mod column_add_tests;
mod connect_tests;
mod connections_hub_tests;
mod controls_a11y_tests;
mod csv_tests;
mod cull_tests;
mod cycle_extra_tests;
mod dashboard_tests;
mod description_history_tests;
mod display_tests;
mod documents_tests;
mod drafts_tests;
mod filter_group_tests;
mod github_tests;
mod header_click_tests;
mod inbox_priority_tests;
mod initiative_plan_tests;
mod initiative_tests;
mod insights_tests;
mod integration_tests;
mod ix_tests;
mod jira_tests;
// Needs the macOS text system.
#[cfg(target_os = "macos")]
mod layout_sweep;
mod layout_tests;
mod link_preview_tests;
mod list_tests;
mod markdown_tests;
mod menu_a11y_tests;
mod menu_key_tests;
mod nav_click_tests;
mod nav_tests;
mod new_issue_link_tests;
mod open_tests;
mod page_board_tests;
mod paint_audit;
mod popover_tests;
mod project_plan_tests;
mod reaction_notice_tests;
mod reaction_tests;
mod read_text_tests;
mod recurrence_tests;
mod rich_menu_tests;
mod roles_tests;
mod scroll_tests;
mod search_tests;
mod settings_tests;
mod sidebar_click_tests;
mod signin_tests;
mod stand_in;
mod subscription_tests;
mod tab_tests;
mod team_tests;
mod template_tests;
mod title_bar_tests;
mod triage_tests;
mod typing_tests;
mod view_bar_tests;
mod wave_d_tests;
mod webhook_tests;

mod issue_flows;

struct Fixture {
    sync: SyncHandle,
    issues: Vec<Uuid>,
    states: Vec<Uuid>,
    me: Uuid,
    _store: SqliteStore,
    _rt: tokio::runtime::Runtime,
}

fn fixture_n(n: usize) -> (Fixture, store_sqlite::SqliteHandle) {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let (ws, team, me) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
    let cfg = RuntimeConfig {
        base_url: "http://127.0.0.1:1".into(),
        token: "x".into(),
        workspace_id: ws,
        user_id: me,
        client_id: Uuid::now_v7(),
        immediate: false,
        codec: protocol::Codec::default(),
    };
    let sync = rt.block_on(SyncHandle::start(cfg, None));
    let mut rows = vec![];
    let mut add = |model: ModelKind, id: Uuid, fields: Fields, groups: Vec<Uuid>| {
        let mut r = Row::new(model, id, fields);
        r.groups = groups;
        rows.push(r);
    };
    add(
        ModelKind::Workspace,
        ws,
        Workspace {
            id: ws,
            name: "Test".into(),
            slug: "t".into(),
            created_at: 0,
        }
        .to_fields(),
        vec![ws],
    );
    add(
        ModelKind::Team,
        team,
        Team {
            id: team,
            name: "Eng".into(),
            key: "ENG".into(),
            created_at: 0,
        }
        .to_fields(),
        vec![team],
    );
    add(
        ModelKind::User,
        me,
        User {
            id: me,
            name: "Ada".into(),
            email: "a@x.com".into(),
            color: "#fff".into(),
            kind: 0,
            created_at: 0,
        }
        .to_fields(),
        vec![ws],
    );
    let keys = fracindex::spread(5);
    let mut states = vec![];
    for (i, (n, k)) in [
        ("Backlog", 0),
        ("Todo", 1),
        ("In Progress", 2),
        ("Done", 3),
        ("Canceled", 4),
    ]
    .iter()
    .enumerate()
    {
        let id = Uuid::from_u128(100 + i as u128);
        states.push(id);
        add(
            ModelKind::WorkflowState,
            id,
            WorkflowState {
                id,
                team_id: team,
                name: (*n).into(),
                kind: *k,
                position: keys[i].clone(),
                color: "#8d969a".into(),
            }
            .to_fields(),
            vec![team],
        );
    }
    let ikeys = fracindex::spread(n);
    let mut issues = vec![];
    for (i, key) in ikeys.iter().enumerate() {
        let id = Uuid::from_u128(1000 + i as u128);
        let _ = n;
        issues.push(id);
        let issue = Issue {
            id,
            team_id: team,
            number: i as i64 + 1,
            title: format!("Issue {i}"),
            description: LoroBytes::default(),
            state_id: states[1],
            priority: 0,
            assignee_id: None,
            delegate_agent_id: None,
            label_ids: vec![],
            estimate: None,
            due_date: None,
            parent_id: None,
            project_id: None,
            cycle_id: None,
            sort_key: key.clone(),
            creator_id: me,
            created_at: 0,
            archived_at: None,
        };
        add(ModelKind::Issue, id, issue.to_fields(), vec![team]);
    }
    sync.with_core(|c| c.install_bootstrap(10, vec![ws, team, me], rows));
    let dir = std::env::temp_dir().join(format!("tracklet-ui-test-{}", Uuid::now_v7()));
    std::fs::create_dir_all(&dir).unwrap();
    let store = SqliteStore::open(dir.join("db.sqlite"), ws).unwrap();
    let handle = store.handle();
    (
        Fixture {
            sync,
            issues,
            states,
            me,
            _store: store,
            _rt: rt,
        },
        handle,
    )
}

fn boot(cx: &mut TestAppContext) -> (Fixture, gpui::Entity<Tracklet>, &mut VisualTestContext) {
    boot_n(cx, 3)
}

fn boot_n(
    cx: &mut TestAppContext,
    n: usize,
) -> (Fixture, gpui::Entity<Tracklet>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        crate::keymap::install(cx);
    });
    let (fx, handle) = fixture_n(n);
    let (sync, me) = (fx.sync.clone(), fx.me);
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        Tracklet::new(sync, handle, me, Instant::now(), window, cx)
    });
    vcx.update(|window, cx| {
        let f = view.read(cx).focus.clone();
        window.focus(&f, cx);
    });
    vcx.run_until_parked();
    (fx, view, vcx)
}

fn state_of(fx: &Fixture, id: Uuid) -> Option<Uuid> {
    fx.sync.read(|c| {
        c.pool
            .get(ModelKind::Issue, id)
            .and_then(|r| r.id_field("state_id"))
    })
}

#[gpui::test]
fn changes_kept_aside_are_reported_at_an_offline_start(cx: &mut TestAppContext) {
    cx.update(|cx| {
        ui::init(cx);
        crate::keymap::install(cx);
    });
    let dir = std::env::temp_dir().join(format!("tracklet-ui-test-{}", Uuid::now_v7()));
    std::fs::create_dir_all(&dir).unwrap();
    let (path, ws, me) = (dir.join("db.sqlite"), Uuid::now_v7(), Uuid::now_v7());
    // One change left for another workspace, so this one must keep it aside.
    let mut theirs = SqliteStore::open(&path, Uuid::now_v7()).unwrap();
    let change = Transaction {
        tx_id: Uuid::now_v7(),
        ops: vec![],
        client_ts: 1,
    };
    sync_client::LocalStore::apply(
        &mut theirs,
        sync_client::PersistBatch {
            outbox_put: vec![change],
            ..Default::default()
        },
    )
    .unwrap();
    theirs.close();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let cfg = RuntimeConfig {
        base_url: "http://127.0.0.1:1".into(),
        token: "x".into(),
        workspace_id: ws,
        user_id: me,
        client_id: Uuid::now_v7(),
        immediate: false,
        codec: protocol::Codec::default(),
    };
    let store = SqliteStore::open(&path, ws).unwrap();
    let handle = store.handle();
    let sync = rt.block_on(SyncHandle::start(cfg, Some(Box::new(store.handle()))));
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        Tracklet::new(sync, handle, me, Instant::now(), window, cx)
    });
    vcx.run_until_parked();
    view.read_with(vcx, |t, _| {
        let said: Vec<_> = t.toasts.iter().map(|(text, _)| text.to_string()).collect();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].ends_with(": 1"), "{said:?}");
    });
    std::fs::remove_dir_all(dir).ok();
}

#[gpui::test]
fn lists_issues_grouped_and_navigates_with_jk(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    view.read_with(vcx, |t, _| {
        assert_eq!(t.issue_count, 3);
        assert_eq!(t.items.len(), 4, "one 'Todo' header plus three issues");
        assert_eq!(t.cursor, 0);
    });
    vcx.simulate_keystrokes("j j");
    view.read_with(vcx, |t, _| assert_eq!(t.cursor, 2));
    vcx.simulate_keystrokes("k");
    view.read_with(vcx, |t, _| assert_eq!(t.cursor, 1));
}

#[gpui::test]
fn create_issue_from_the_keyboard(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    vcx.simulate_keystrokes("c");
    view.read_with(vcx, |t, _| {
        assert!(t.overlay == Overlay::Create, "C opens the create modal")
    });
    vcx.simulate_input("Ship the sync engine");
    vcx.simulate_keystrokes("enter");
    view.read_with(vcx, |t, _| assert!(t.overlay == Overlay::None));
    let found = fx.sync.read(|c| {
        c.pool
            .all(ModelKind::Issue)
            .find(|r| r.str("title") == "Ship the sync engine")
            .cloned()
    });
    let row = found.expect("optimistically visible in the same frame");
    assert_eq!(
        row.int("number"),
        0,
        "number is a placeholder until the server assigns it"
    );
    assert!(fx.sync.status().pending >= 1, "queued in the outbox");
    view.read_with(vcx, |t, _| assert_eq!(t.issue_count, 4));
}

#[gpui::test]
fn change_status_from_the_keyboard_and_undo(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let first = fx.issues[0];
    assert_eq!(state_of(&fx, first), Some(fx.states[1]));
    vcx.simulate_keystrokes("s");
    view.read_with(vcx, |t, _| assert!(t.overlay == Overlay::Picker));
    vcx.simulate_input("done");
    vcx.simulate_keystrokes("enter");
    assert_eq!(state_of(&fx, first), Some(fx.states[3]), "moved to Done");
    view.read_with(vcx, |t, _| assert!(t.overlay == Overlay::None));
    vcx.simulate_keystrokes("cmd-z");
    assert_eq!(
        state_of(&fx, first),
        Some(fx.states[1]),
        "undo restores Todo"
    );
    vcx.simulate_keystrokes("cmd-shift-z");
    assert_eq!(state_of(&fx, first), Some(fx.states[3]), "redo re-applies");
}

#[gpui::test]
fn command_palette_jumps_to_views(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    vcx.simulate_keystrokes("cmd-k");
    view.read_with(vcx, |t, _| assert!(t.overlay == Overlay::Palette));
    vcx.simulate_input("inbox");
    vcx.simulate_keystrokes("enter");
    view.read_with(vcx, |t, _| {
        assert!(t.view == View::Inbox);
        assert!(t.overlay == Overlay::None);
    });
    // G then M
    vcx.simulate_keystrokes("g m");
    view.read_with(vcx, |t, _| assert!(t.view == View::MyIssues));
}

#[gpui::test]
fn optimistic_update_then_rollback_on_rejection(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let id = fx.issues[1];
    vcx.simulate_keystrokes("j p");
    vcx.simulate_input("urgent");
    vcx.simulate_keystrokes("enter");
    let prio = |fx: &Fixture| {
        fx.sync
            .read(|c| c.pool.get(ModelKind::Issue, id).map(|r| r.int("priority")))
    };
    assert_eq!(prio(&fx), Some(1), "visible immediately");
    // the server rejects the transaction
    let tx: Transaction = fx
        .sync
        .read(|c| c.pending_txs().next().expect("pending").tx.clone());
    fx.sync.with_core(|c| {
        c.poll_outgoing();
        c.on_server(
            ServerMsg::Nack {
                tx_id: tx.tx_id,
                error: "permission denied".into(),
            },
            0,
        );
    });
    view.update(vcx, |t, cx| t.on_data(cx));
    assert_eq!(prio(&fx), Some(0), "rolled back");
    let toasts = view.read_with(vcx, |t, _| t.toasts.len());
    assert_eq!(toasts, 1, "the rejection is told once");
}

/// UI-thread work at 10k issues: a keystroke (coalesced title edit + incremental query update) and a
/// full list rebuild. Budget: < 4 ms per keystroke in release. This is a debug build on a shared
/// machine, so the check is the typical keystroke (the median of 200, which one slow stretch of the
/// machine cannot move; the worst one is only reported) against a bound twice its usual cost: a
/// keystroke that starts to cost with the size of the list still trips it.
#[gpui::test]
fn ui_thread_work_at_10k_issues(cx: &mut TestAppContext) {
    /// The typical keystroke's most, in a debug build (about 40 ms on the nightly runner).
    const TYPICAL_MAX: std::time::Duration = std::time::Duration::from_millis(80);
    let (fx, view, vcx) = boot_n(cx, 10_000);
    view.read_with(vcx, |t, _| assert_eq!(t.issue_count, 10_000));
    let id = fx.issues[5000];
    let mut each = Vec::with_capacity(200);
    for i in 0..200 {
        let t0 = Instant::now();
        let mut f = Fields::new();
        f.insert("title".into(), Value::Str(format!("typing {i}")));
        fx.sync
            .with_core(|c| c.mutate_coalesced(ModelKind::Issue, id, f, 0))
            .unwrap();
        view.update(vcx, |t, cx| t.on_data(cx));
        each.push(t0.elapsed());
    }
    let t0 = Instant::now();
    view.update(vcx, |t, cx| t.rebuild_query(cx));
    let rebuild = t0.elapsed();
    each.sort();
    let (median, worst) = (each[each.len() / 2], each[each.len() - 1]);
    let mean = each.iter().sum::<std::time::Duration>() / each.len() as u32;
    eprintln!(
        "keystroke path (UI-thread work, debug): median {median:?}, mean {mean:?}, worst {worst:?}; full 10k query rebuild {rebuild:?}"
    );
    assert!(
        median < TYPICAL_MAX,
        "debug-build sanity bound: the typical keystroke took {median:?} (worst {worst:?})"
    );
}
