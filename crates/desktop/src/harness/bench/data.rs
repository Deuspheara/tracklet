//! Timings of what happens behind the screens on the rich workspace: the local database, startup,
//! rebuilding the list and applying changes.
use super::{fixture, scenarios};
use crate::data::{Lookup, View};
use gpui::{AppContext as _, AsyncApp};
use model::*;
use protocol::{Action, Packet, ServerMsg, SyncAction};
use store_sqlite::SqliteStore;
use sync_client::runtime::SyncHandle;
use sync_client::{LocalStore, PersistBatch};
use uuid::Uuid;
use web_time::Instant;

const DELTA: usize = 1_000;

fn ms<R>(f: impl FnOnce() -> R) -> (R, f32) {
    let t = Instant::now();
    let r = f();
    (r, t.elapsed().as_secs_f32() * 1000.0)
}

/// The middle of five runs.
fn median(mut f: impl FnMut() -> f32) -> f32 {
    let mut v: Vec<f32> = (0..5).map(|_| f()).collect();
    v.sort_by(f32::total_cmp);
    v[2]
}

/// A batch of title changes to `DELTA` issues, as the server would send it.
fn delta(from: i64) -> Packet {
    let actions = (0..DELTA)
        .map(|i| {
            let mut data = Fields::default();
            data.insert(
                "title".into(),
                Value::Str(format!("Issue {i}: renamed by someone else ({from})")),
            );
            SyncAction {
                sync_id: from + i as i64 + 1,
                model: ModelKind::Issue,
                model_id: fixture::issue_id(i),
                action: Action::Update,
                data,
                groups: vec![fixture::TEAM],
                row_groups: vec![],
                tx_id: Uuid::now_v7(),
                actor_id: fixture::ME,
                ts: 0,
            }
        })
        .collect();
    Packet {
        from_sync_id: from,
        to_sync_id: from + DELTA as i64,
        actions,
    }
}

/// Run every data timing; the JSON members of `data_ms`.
pub(super) async fn run(cx: &mut AsyncApp) -> String {
    let mut out: Vec<(&str, f32)> = vec![];
    // First sync: every row written to an empty local database.
    let rows = fixture::rows(10_000, true);
    let count = rows.len();
    let (path, mut store) = fixture::temp_store();
    let mut batch = PersistBatch {
        replace_all: true,
        cursor: Some(10),
        groups: Some(vec![fixture::WORKSPACE, fixture::TEAM, fixture::ME]),
        ..Default::default()
    };
    for r in &rows {
        batch.rows.insert((r.model, r.id), Some(r.clone()));
    }
    out.push(("sqlite_write_all", ms(|| store.apply_sync(batch.clone())).1));
    // The same rows again, one delta's worth: what catching up costs the database thread.
    let mut small = PersistBatch::default();
    for r in rows
        .iter()
        .filter(|r| r.model == ModelKind::Issue)
        .take(DELTA)
    {
        small.rows.insert((r.model, r.id), Some(r.clone()));
    }
    out.push(("sqlite_write_1000_issues", ms(|| store.apply_sync(small)).1));
    out.push(("sqlite_load", ms(|| store.load().map(|s| s.is_some())).1));
    store.close();

    // Startup from that database.
    let store = SqliteStore::open(&path, fixture::WORKSPACE).expect("reopen");
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    let boxed: Box<dyn LocalStore> = Box::new(store.handle());
    let (sync, hydrate) = ms(|| rt.block_on(SyncHandle::start(fixture::config(), Some(boxed))));
    out.push(("startup_open_store_and_hydrate", hydrate));
    out.push((
        "startup_lookup_build",
        median(|| ms(|| sync.read(Lookup::build)).1),
    ));
    let (o, open) = ms(|| {
        let o = scenarios::open(cx, sync.clone(), store.handle());
        scenarios::draw(cx, o.window);
        o
    });
    out.push(("startup_first_screen", open));

    let view = o.view.clone();
    let _ = cx.update_window(o.window, |_, window, cx| {
        view.update(cx, |t, cx| {
            t.set_view(View::Team(fixture::TEAM), window, cx)
        });
    });
    out.push((
        "list_rebuild_query",
        median(|| cx.update(|cx| view.update(cx, |t, cx| ms(|| t.rebuild_query(cx)).1))),
    ));
    out.push((
        "list_rebuild_items",
        median(|| cx.update(|cx| view.update(cx, |t, _| ms(|| t.rebuild_items()).1))),
    ));

    // One edit of one's own.
    let mut n = 0;
    out.push((
        "apply_one_edit",
        median(|| {
            n += 1;
            let mut fields = Fields::default();
            fields.insert("priority".into(), Value::Int(n % 5));
            sync.with_core(|c| {
                let _ = c.mutate(
                    vec![protocol::Op::Update {
                        model: ModelKind::Issue,
                        id: fixture::issue_id(1),
                        fields,
                    }],
                    0,
                );
            });
            cx.update(|cx| view.update(cx, |t, cx| ms(|| t.on_data(cx)).1))
        }),
    ));
    // A thousand changes from the server at once.
    let mut from = sync.read(|c| c.cursor);
    let mut core_ms = vec![];
    let ui = median(|| {
        let packet = delta(from);
        from = packet.to_sync_id;
        core_ms.push(sync.with_core(|c| ms(|| c.on_server(ServerMsg::Delta(packet), 0)).1));
        cx.update(|cx| view.update(cx, |t, cx| ms(|| t.on_data(cx)).1))
    });
    core_ms.sort_by(f32::total_cmp);
    out.push(("apply_1000_changes_sync", core_ms[2]));
    out.push(("apply_1000_changes_ui", ui));

    let _ = cx.update_window(o.window, |_, window, _| window.remove_window());
    let body: Vec<String> = std::iter::once(format!("    \"rows\": {count}"))
        .chain(out.iter().map(|(name, v)| {
            eprintln!("{name}: {v:.2} ms");
            format!("    \"{name}\": {v:.2}")
        }))
        .collect();
    body.join(",\n")
}
