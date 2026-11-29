//! `--bench-scroll <out.json>`: auto-scrolls a 10k-issue list offscreen and records frame times
//! (p50/p95/p99 and slow frames against the 120 Hz budget). `TRACKLET_BENCH_INSIGHTS=1`
//! scrolls with the insights panel open.
use crate::app::Tracklet;
use gpui::{App, AppContext as _, Bounds, WindowBounds, WindowOptions, point, px, size};
use model::Entity as _;
use model::*;
use std::time::Duration;
use store_sqlite::SqliteStore;
use sync_client::runtime::{RuntimeConfig, SyncHandle};
use uuid::Uuid;
use web_time::Instant;

/// Live handles of the synthetic 10k-issue workspace.
pub struct Fixture {
    pub sync: SyncHandle,
    pub me: Uuid,
    pub _store: SqliteStore,
    pub _rt: tokio::runtime::Runtime,
}

/// Build a synthetic workspace with `n` issues.
pub fn fixture_n(n: usize) -> (Fixture, store_sqlite::SqliteHandle) {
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
            title: format!("Issue {i}: synthetic benchmark title for row {i}"),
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
            me,
            _store: store,
            _rt: rt,
        },
        handle,
    )
}

/// `--bench-scroll <out.json>` argument, if present.
pub fn parse() -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter()
        .position(|x| x == "--bench-scroll")
        .and_then(|i| a.get(i + 1).cloned())
}

/// Run the scroll bench and write the JSON summary.
pub fn run(cx: &mut App, out: String) {
    crate::capture::go_background_pub();
    crate::frames::set_manual(true);
    ui::init(cx);
    crate::keymap::install(cx);
    let (fx, handle) = fixture_n(10_000);
    let (sync, me) = (fx.sync.clone(), fx.me);
    let bounds = Bounds::new(point(px(-30000.), px(-30000.)), size(px(1440.), px(900.)));
    let entity = std::sync::Arc::new(std::sync::Mutex::new(None));
    let e2 = entity.clone();
    let window = cx
        .open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                ..Default::default()
            },
            move |window, cx| {
                let v = cx.new(|cx| Tracklet::new(sync, handle, me, Instant::now(), window, cx));
                *e2.lock().unwrap() = Some(v.clone());
                v
            },
        )
        .expect("open window");
    cx.spawn(async move |cx| {
        let _fx = fx;
        let any: gpui::AnyWindowHandle = window.into();
        cx.background_executor().timer(Duration::from_millis(1500)).await;
        let _ = cx.update_window(any, |_, window, cx| { let a = window.draw(cx); a.clear(cx) });
        crate::frames::clear();
        let view = entity.lock().unwrap().clone().unwrap();
        let insights = std::env::var_os("TRACKLET_BENCH_INSIGHTS").is_some();
        if insights {
            let _ = cx.update_window(any, |_, window, cx| {
                view.update(cx, |t, cx| t.toggle_insights(false, window, cx));
                // The first draw starts the collection of the 10k issues.
                { let a = window.draw(cx); a.clear(cx) };
            });
            cx.background_executor().timer(Duration::from_millis(500)).await;
        }
        let steps = 600;
        let t0 = Instant::now();
        for _ in 0..steps {
            cx.update(|app| {
                view.update(app, |t, cx| {
                    t.list_state.scroll_by(px(44. * 3.));
                    cx.notify();
                });
            });
            // Offscreen windows get no display-link frames: draw explicitly and time it
            // (layout + paint of the visible range; excludes GPU present).
            let _ = cx.update_window(any, |_, window, cx| {
                let t = Instant::now();
                { let a = window.draw(cx); a.clear(cx) };
                crate::frames::record(t.elapsed().as_secs_f32() * 1000.0);
            });
            cx.background_executor().timer(Duration::from_millis(8)).await;
        }
        let wall = t0.elapsed().as_secs_f32();
        let frames = crate::frames::snapshot();
        let (p50, p95, p99, slow) = crate::frames::summary(&frames, 8.4);
        let json = format!(
            "{{\n  \"issues\": 10000,\n  \"insights_panel\": {insights},\n  \"scroll_steps\": {steps},\n  \"frames_rendered\": {},\n  \"wall_s\": {wall:.2},\n  \"frame_ms_p50\": {p50:.2},\n  \"frame_ms_p95\": {p95:.2},\n  \"frame_ms_p99\": {p99:.2},\n  \"slow_frames_over_8_4ms\": {slow}\n}}\n",
            frames.len()
        );
        std::fs::write(&out, &json).ok();
        eprintln!("{json}");
        cx.update(|cx| cx.quit());
    })
    .detach();
}
