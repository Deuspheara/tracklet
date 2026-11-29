//! CSV export and import with real clicks and keys: the command menu and context menu write a
//! file, the dialog maps columns, dry-runs, creates in batches, reports and undoes.
use super::*;
use crate::data::{COLUMNS, parse};
use gpui::{Modifiers, Pixels, Point};
use std::path::PathBuf;

fn draw(vcx: &mut VisualTestContext) {
    for _ in 0..3 {
        vcx.update(|window, _| window.refresh());
        vcx.run_until_parked();
    }
}

/// Click the middle of the element probed as `key`.
fn click(key: &str, vcx: &mut VisualTestContext) {
    ui::force_probes();
    // A closing dialog keeps an input shield for its exit animation.
    ui::motion::force_reduce_motion();
    draw(vcx);
    let at: Point<Pixels> = vcx
        .update(|_, cx| ui::bounds_of(cx, key))
        .unwrap_or_else(|| panic!("no element {key}"))
        .center();
    vcx.simulate_click(at, Modifiers::default());
    draw(vcx);
}

/// Let background work and the pauses between batches finish.
fn finish(vcx: &mut VisualTestContext) {
    for _ in 0..200 {
        vcx.run_until_parked();
        vcx.executor()
            .advance_clock(std::time::Duration::from_millis(20));
    }
    draw(vcx);
}

struct Dir(PathBuf);
impl Dir {
    fn new() -> Dir {
        let d = std::env::temp_dir().join(format!("tracklet-csv-{}", Uuid::now_v7()));
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }
    fn file(&self, name: &str, text: &str) -> PathBuf {
        let p = self.0.join(name);
        std::fs::write(&p, text).unwrap();
        p
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn issues(fx: &Fixture) -> Vec<Issue> {
    let mut v: Vec<Issue> = fx.sync.read(|c| {
        c.pool
            .all(ModelKind::Issue)
            .filter_map(Row::to_entity)
            .collect()
    });
    v.sort_by_key(|i| i.sort_key.clone());
    v
}

fn by_title(fx: &Fixture, title: &str) -> Issue {
    issues(fx)
        .into_iter()
        .find(|i| i.title == title)
        .unwrap_or_else(|| panic!("no issue {title}"))
}

fn stage(view: &gpui::Entity<Tracklet>, vcx: &mut VisualTestContext) -> &'static str {
    view.read_with(vcx, |t, _| match t.import.as_ref().map(|i| &i.stage) {
        None => "none",
        Some(ImportStage::Pick { error: None }) => "pick",
        Some(ImportStage::Pick { .. }) => "error",
        Some(ImportStage::Reading { .. }) => "reading",
        Some(ImportStage::Mapping(_)) => "mapping",
        Some(ImportStage::Running(_)) => "running",
        Some(ImportStage::Report(_)) => "report",
    })
}

/// Open the dialog from the command menu and choose `file` in the system panel.
fn open_with_file(vcx: &mut VisualTestContext, file: PathBuf) {
    vcx.simulate_keystrokes("cmd-k");
    vcx.simulate_input("import issues");
    vcx.simulate_keystrokes("enter");
    click("import-choose", vcx);
    assert!(vcx.did_prompt_for_paths());
    vcx.simulate_path_prompt_response(|options| {
        assert!(options.files && !options.multiple);
        Some(vec![file])
    });
    finish(vcx);
}

const CSV: &str = "Name of thing,Status,Priority,Labels,ID,Parent issue\r\n\
    \"'=SUM(A1)\",In Progress,Urgent,Imported,X-1,\r\n\
    child,Done,Low,\"Imported, Other\",X-2,X-1\r\n\
    ,Todo,,,X-3,\r\n\
    linked,nonsense,,,X-4,ENG-1\r\n";

#[gpui::test]
fn a_file_is_mapped_checked_imported_and_undone(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let dir = Dir::new();
    let file = dir.file("other-tool.csv", CSV);
    open_with_file(vcx, file);
    assert_eq!(stage(&view, vcx), "mapping");
    // nothing recognises the first column as the title: say so, import nothing
    click("import-run", vcx);
    assert_eq!(stage(&view, vcx), "mapping");
    assert_eq!(issues(&fx).len(), 3);
    // map it from its dropdown (the first choice is "Don't import", then Title)
    click("import-column-0", vcx);
    vcx.simulate_keystrokes("down enter");
    finish(vcx);
    let plan = |vcx: &mut VisualTestContext| {
        view.read_with(vcx, |t, _| {
            let Some(ImportStage::Mapping(m)) = t.import.as_ref().map(|i| &i.stage) else {
                panic!("not mapping")
            };
            let p = m.plan.clone().expect("dry run done");
            (p.issues.len(), p.skipped.len(), p.new_labels.len())
        })
    };
    assert_eq!(plan(vcx), (3, 1, 0));
    assert_eq!(issues(&fx).len(), 3, "a dry run writes nothing");
    click("import-labels", vcx);
    finish(vcx);
    assert_eq!(plan(vcx), (3, 1, 2));

    click("import-run", vcx);
    finish(vcx);
    assert_eq!(stage(&view, vcx), "report");
    assert_eq!(issues(&fx).len(), 6);
    let parent = by_title(&fx, "=SUM(A1)");
    assert_eq!(
        (parent.priority, parent.state_id, parent.creator_id),
        (1, fx.states[2], fx.me)
    );
    assert_eq!(parent.label_ids.len(), 1);
    let child = by_title(&fx, "child");
    assert_eq!(child.parent_id, Some(parent.id));
    assert_eq!(child.label_ids.len(), 2);
    let linked = by_title(&fx, "linked");
    assert_eq!(linked.parent_id, Some(fx.issues[0]), "an existing parent");
    assert_eq!(linked.state_id, fx.states[1], "unknown status: the default");
    let order: Vec<_> = issues(&fx)
        .iter()
        .take(3)
        .map(|i| i.title.clone())
        .collect();
    assert_eq!(order, ["=SUM(A1)", "child", "linked"], "file order, on top");
    let report = view.read_with(vcx, |t, _| t.import_report_text().unwrap());
    assert!(report.contains("3 of 3 issues created"), "{report}");
    assert!(report.contains("Row 4 skipped: no title"), "{report}");
    assert!(report.contains("Unknown statuses"), "{report}");
    assert!(fx.sync.status().pending >= 1);

    // ⌘Z does not take a random batch away
    vcx.simulate_keystrokes("escape");
    vcx.simulate_keystrokes("cmd-z");
    assert_eq!(issues(&fx).len(), 6);
    // the report is still there when the dialog is opened again
    vcx.simulate_keystrokes("cmd-k");
    vcx.simulate_input("import issues");
    vcx.simulate_keystrokes("enter");
    assert_eq!(stage(&view, vcx), "report");
    click("import-undo", vcx);
    finish(vcx);
    assert_eq!(issues(&fx).len(), 3, "the three imported ones are gone");
    let labels = fx.sync.read(|c| c.pool.all(ModelKind::Label).count());
    assert_eq!(labels, 0, "with the labels nothing else uses");
    click("import-done", vcx);
    vcx.simulate_keystrokes("cmd-k");
    vcx.simulate_input("import issues");
    vcx.simulate_keystrokes("enter");
    assert_eq!(stage(&view, vcx), "pick", "done starts over");
}

#[gpui::test]
fn a_large_file_arrives_in_batches_and_can_be_stopped(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let dir = Dir::new();
    let rows: String = (0..450).map(|i| format!("Task {i:03}\n")).collect();
    let file = dir.file("big.csv", &format!("Title\n{rows}"));
    open_with_file(vcx, file);
    click("import-run", vcx);
    // The first batch is written, the app stays responsive in between.
    assert_eq!(stage(&view, vcx), "running");
    let first = issues(&fx).len() - 3;
    assert!((1..450).contains(&first), "{first}");
    click("import-stop", vcx);
    finish(vcx);
    assert_eq!(stage(&view, vcx), "report");
    let written = issues(&fx).len() - 3;
    assert!(written < 450, "stopped early: {written}");
    view.read_with(vcx, |t, _| {
        let Some(ImportStage::Report(r)) = t.import.as_ref().map(|i| &i.stage) else {
            panic!("no report")
        };
        assert_eq!((r.created.len(), r.planned), (written, 450));
        assert!(r.stopped.is_some());
    });
    let sizes = fx
        .sync
        .read(|c| c.pending_txs().map(|p| p.tx.ops.len()).collect::<Vec<_>>());
    assert!(sizes.iter().all(|n| *n <= 100), "{sizes:?}");

    // again, to the end
    click("import-another", vcx);
    click("import-choose", vcx);
    let file = dir.0.join("big.csv");
    vcx.simulate_path_prompt_response(|_| Some(vec![file]));
    finish(vcx);
    click("import-run", vcx);
    finish(vcx);
    assert_eq!(issues(&fx).len(), 3 + written + 450);
}

#[gpui::test]
fn unreadable_files_say_why(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let dir = Dir::new();
    let file = dir.file("broken.csv", "Title\n\"never closed\n");
    open_with_file(vcx, file);
    assert_eq!(stage(&view, vcx), "error");
    view.read_with(vcx, |t, _| {
        let Some(ImportStage::Pick { error: Some(e) }) = t.import.as_ref().map(|i| &i.stage) else {
            panic!()
        };
        assert!(e.contains("line 2"), "{e}");
    });
    assert_eq!(issues(&fx).len(), 3);
    vcx.simulate_keystrokes("escape");
    view.read_with(vcx, |t, _| assert!(t.overlay == Overlay::None));
}

#[gpui::test]
fn the_view_a_team_and_a_selection_export_to_the_chosen_file(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let dir = Dir::new();
    view.update(vcx, |t, cx| {
        t.set_field(&[fx.issues[1]], "priority", Value::Int(1), cx);
        let mut f = Fields::new();
        f.insert("title".into(), Value::Str("=cmd|' /C calc'!A1".into()));
        t.mutate(
            vec![protocol::Op::Update {
                model: ModelKind::Issue,
                id: fx.issues[0],
                fields: f,
            }],
            cx,
        );
    });
    let save = |vcx: &mut VisualTestContext, name: &str| {
        let path = dir.0.join(name);
        assert!(vcx.did_prompt_for_new_path(), "the save panel opens");
        let chosen = path.clone();
        vcx.simulate_new_path_selection(move |_| Some(chosen));
        finish(vcx);
        path
    };
    vcx.simulate_keystrokes("cmd-k");
    vcx.simulate_input("export this view");
    vcx.simulate_keystrokes("enter");
    // a name without an extension gets one
    let path = save(vcx, "view").with_extension("csv");
    let table = parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(table.headers, COLUMNS);
    assert_eq!(table.rows.len(), 3);
    let titles: Vec<&str> = table.rows.iter().map(|r| r[2].as_str()).collect();
    assert!(
        titles.contains(&"'=cmd|' /C calc'!A1"),
        "formulas are defused: {titles:?}"
    );
    view.read_with(vcx, |t, _| {
        assert!(t.toasts.iter().any(|x| x.0.contains("Exported 3 issues")))
    });

    // two selected issues, from the keyboard
    vcx.simulate_keystrokes("x j x cmd-k");
    vcx.simulate_input("export selected");
    vcx.simulate_keystrokes("enter");
    let path = save(vcx, "selected.csv");
    let table = parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(table.rows.len(), 2);

    // the whole team, and cancelling writes nothing
    vcx.simulate_keystrokes("escape cmd-k");
    vcx.simulate_input("export eng team");
    vcx.simulate_keystrokes("enter");
    assert!(vcx.did_prompt_for_new_path());
    vcx.simulate_new_path_selection(|_| None);
    finish(vcx);
    assert_eq!(std::fs::read_dir(&dir.0).unwrap().count(), 2);

    // an export comes back as the same issues
    let file = dir.0.join("view.csv");
    open_with_file(vcx, file);
    click("import-run", vcx);
    finish(vcx);
    assert_eq!(issues(&fx).len(), 6);
    let copies: Vec<Issue> = issues(&fx)
        .into_iter()
        .filter(|i| i.title == "=cmd|' /C calc'!A1")
        .collect();
    assert_eq!(copies.len(), 2, "the apostrophe is removed again");
}

/// UI-thread work of a 10,000-row import: the click (building the batches) and each batch.
/// `cargo test --release -p desktop ten_thousand_rows -- --ignored --nocapture`
#[gpui::test]
#[ignore = "timing run, release only"]
fn ten_thousand_rows_stay_responsive(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let dir = Dir::new();
    let rows: String = (0..10_000)
        .map(|i| format!("Task {i},Todo,High,\"Some longer description of task {i}\"\n"))
        .collect();
    let file = dir.file(
        "huge.csv",
        &format!("Title,Status,Priority,Description\n{rows}"),
    );
    open_with_file(vcx, file);
    assert_eq!(stage(&view, vcx), "mapping");
    let start = Instant::now();
    view.update(vcx, |t, cx| t.run_import(cx));
    let click = start.elapsed();
    let (mut worst, mut total, mut steps) = (std::time::Duration::ZERO, click, 0);
    while stage(&view, vcx) == "running" {
        let start = Instant::now();
        vcx.executor()
            .advance_clock(std::time::Duration::from_millis(16));
        vcx.run_until_parked();
        let took = start.elapsed();
        worst = worst.max(took);
        total += took;
        steps += 1;
    }
    assert_eq!(issues(&fx).len(), 10_003);
    eprintln!("import 10k: start {click:?}, worst batch {worst:?}, {steps} batches, {total:?}");
    assert!(worst < std::time::Duration::from_millis(100), "{worst:?}");
}
