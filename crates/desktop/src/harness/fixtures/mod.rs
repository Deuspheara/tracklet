//! Deterministic fixture workspaces for `--capture` (fixed ids, names, dates; no network).
//!
//! Owns: the scene registry (`is_known`) and `build(name)`. Scene files, one per family:
//! `default` (scene `default`), `studio_list` + `studio_detail` (list-*, detail-*, filter-*,
//! display-*, picker-*, states-*), `board` (board-ref, board-light-4col), `inbox` (inbox-*),
//! `settings` (settings-*), `create` (create-dark, create-ref, picker-status*), `my_issues`
//! (my-issues-*, search-*), `projects` (roadmap-*); shared helpers in `builders`.
//! Not allowed: imported by screens (dev/test only).
use model::*;
use store_sqlite::{SqliteHandle, SqliteStore};
use sync_client::runtime::{RuntimeConfig, SyncHandle};

mod board;
mod builders;
mod create;
mod default;
mod inbox;
mod initiatives;
mod my_issues;
mod projects;
mod settings;
mod sidebar_scene;
mod stress;
mod studio_detail;
mod studio_list;

pub use builders::{FIXED_NOW_MS, Fixture};
use builders::{Ids, id};
pub use sidebar_scene::apply_scene;

/// Fixture names accepted by `--fixture`. `default` is the generic 48-issue workspace; every other
/// name selects the Studio dataset (workspace "Harbor Studio", team HBR) that fills
/// the scene names the capture scripts pass.
pub fn is_known(name: &str) -> bool {
    name == "default" || name == "stress" || is_studio(name)
}

fn is_studio(name: &str) -> bool {
    matches!(
        name,
        "list-ref"
            | "detail-ref"
            | "board-ref"
            | "board-light-4col"
            | "inbox-ref"
            | "inbox-detail-dark-pane"
            | "create-dark"
            | "create-ref"
            | "picker-ref"
    ) || name.starts_with("my-issues")
        || name.starts_with("picker-")
        || name.starts_with("list-")
        || name.starts_with("filter-")
        || name.starts_with("display-")
        || name.starts_with("detail-")
        || name.starts_with("settings-")
        || name.starts_with("roadmap-")
        || name.starts_with("search-")
        || name.starts_with("states-")
}

/// Build the named fixture workspace and its local store (see `is_known`).
pub fn build(name: &str) -> (Fixture, SqliteHandle) {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let mut rows = vec![];
    let base = default::base_workspace(&mut rows, is_studio(name));
    if name == "stress" {
        stress::stress(&mut rows, &base);
    }
    if name == "default" {
        initiatives::add_initiatives(&mut rows, &base);
    }
    let (ws, eng, des, me) = (base.ws, base.eng, base.des, base.me);
    let (users, states, labels, projects) = (base.users, base.states, base.labels, base.projects);
    let cfg = RuntimeConfig {
        base_url: "http://127.0.0.1:1".into(),
        token: "x".into(),
        workspace_id: ws,
        user_id: me,
        client_id: id(9999),
        immediate: false,
        codec: protocol::Codec::default(),
    };
    let sync = rt.block_on(SyncHandle::start(cfg, None));
    let mut groups = vec![ws, eng, des, me];
    if is_studio(name) {
        let ids = Ids {
            eng,
            des,
            me,
            users: &users,
            states: &states[0],
            labels: &labels,
            projects: &projects,
        };
        studio_list::studio(&mut rows, &ids);
        if matches!(name, "board-light-4col" | "board-ref") {
            board::board_ref(&mut rows, &ids);
        }
        if name.starts_with("roadmap-") {
            projects::roadmap_ref(&mut rows, &ids);
        }
        if name.starts_with("inbox-") {
            inbox::inbox_ref(&mut rows, &ids);
        }
        if name.starts_with("my-issues") || name.starts_with("search-") {
            board::board_ref(&mut rows, &ids);
            my_issues::my_issues_ref(&mut rows, &ids);
        }
        if name.starts_with("search-") {
            // The light search scenes draw the Done glyph darker than the dark ones.
            builders::set(
                &mut rows,
                ModelKind::WorkflowState,
                ids.states[4],
                "color",
                Value::Str("#4b55ce".into()),
            );
            for r in rows.iter_mut().filter(|r| r.model == ModelKind::Issue) {
                let h = match r.str("title") {
                    "Implement shared calendar editing" | "Implement calendar feed export" => 3,
                    "Implement the opening hours timeline" => 2,
                    _ => continue,
                };
                r.fields.insert(
                    "created_at".into(),
                    Value::Int(FIXED_NOW_MS - h * 3_600_000),
                );
            }
        }
        if name.starts_with("states-empty") {
            // An empty workspace: teams, states and people only.
            rows.retain(|r| {
                !matches!(
                    r.model,
                    ModelKind::Issue
                        | ModelKind::Comment
                        | ModelKind::Notification
                        | ModelKind::Project
                        | ModelKind::Cycle
                        | ModelKind::IssueHistory
                        | ModelKind::Attachment
                )
            });
        }
        if matches!(name, "create-dark" | "create-ref") {
            create::create_ref(&mut rows, &ids);
        }
        if name.starts_with("picker-status") {
            create::picker_status_ref(&mut rows, &ids);
        }
        groups.retain(|g| *g != des);
    }
    settings::settings_rows(&mut rows, name, ws, &users, me);
    groups.dedup();
    // The local FTS index (palette and search page) needs the issue and comment rows too.
    let searched: Vec<Row> = rows
        .iter()
        .filter(|r| matches!(r.model, ModelKind::Issue | ModelKind::Comment))
        .cloned()
        .collect();
    sync.with_core(|c| c.install_bootstrap(10, groups, rows));
    let dir = std::env::temp_dir().join(format!("tracklet-capture-{}", std::process::id()));
    // A process that had this id before may have left a database behind, possibly half made.
    static FRESH: std::sync::Once = std::sync::Once::new();
    FRESH.call_once(|| {
        let _ = std::fs::remove_dir_all(&dir);
    });
    std::fs::create_dir_all(&dir).unwrap();
    // A file per scene: the store of an earlier one may still be writing.
    static SCENE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = SCENE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let store = SqliteStore::open(dir.join(format!("db-{n}.sqlite")), ws).unwrap();
    let handle = store.handle();
    let mut batch = sync_client::PersistBatch::default();
    for r in searched {
        batch.rows.insert((r.model, r.id), Some(r));
    }
    handle.apply_async(batch);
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
