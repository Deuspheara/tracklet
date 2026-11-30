//! Wave D flows on `TestAppContext`: milestones, project updates, saved views and the cycle job.
use super::*;
use crate::data::{Filter, today};
use crate::screens::projects::Dlg;
use protocol::Op;

fn new_project(view: &gpui::Entity<Tracklet>, vcx: &mut VisualTestContext) -> Uuid {
    let id = Uuid::from_u128(900);
    view.update(vcx, |t, cx| {
        let p = Project {
            id,
            name: "Roadmap".into(),
            summary: String::new(),
            state: 1,
            lead_id: None,
            start_date: Some(today() - 5),
            target_date: Some(today() + 30),
            color: "#5f64d5".into(),
            archived_at: None,
        };
        t.mutate(
            vec![Op::Insert {
                model: ModelKind::Project,
                id,
                fields: p.to_fields(),
            }],
            cx,
        );
    });
    id
}

fn milestones(fx: &Fixture, project: Uuid) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = fx.sync.read(|c| {
        c.pool
            .by_index(ModelKind::Milestone, "project_id", project)
            .map(|r| (r.str("name").to_string(), r.str("sort_key").to_string()))
            .collect()
    });
    v.sort_by(|a, b| a.1.cmp(&b.1));
    v
}

#[gpui::test]
fn milestone_create_reorder_complete_and_link_issue(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let project = new_project(&view, vcx);
    for name in ["Alpha", "Beta"] {
        view.update_in(vcx, |t, window, cx| {
            t.open_milestone_dialog(project, None, window, cx);
            t.proj.name.update(cx, |i, cx| i.set_text(name, cx));
            assert!(matches!(t.proj.dlg, Some(Dlg::Milestone(..))));
            t.submit_project_dialog(cx);
            assert!(t.proj.dlg.is_none());
        });
    }
    let names: Vec<String> = milestones(&fx, project).into_iter().map(|m| m.0).collect();
    assert_eq!(names, ["Alpha", "Beta"], "created in order");

    // Empty name is rejected and keeps the dialog open.
    view.update_in(vcx, |t, window, cx| {
        t.open_milestone_dialog(project, None, window, cx);
        t.submit_project_dialog(cx);
        assert!(t.proj.error.is_some() && t.proj.dlg.is_some());
        t.close_project_dialog(cx);
    });

    // Reorder: move Beta up.
    let beta = view.read_with(vcx, |t, _| {
        t.milestone_rows(project)
            .into_iter()
            .find(|m| m.name == "Beta")
            .unwrap()
            .id
    });
    view.update(vcx, |t, cx| t.move_milestone(project, beta, -1, cx));
    let names: Vec<String> = milestones(&fx, project).into_iter().map(|m| m.0).collect();
    assert_eq!(names, ["Beta", "Alpha"]);

    // Link an issue to Beta; progress counts it, completing the milestone makes it 100%.
    let issue = fx.issues[0];
    view.update(vcx, |t, cx| {
        let mut f = Fields::new();
        f.insert("project_id".into(), Value::Id(project));
        t.mutate(
            vec![Op::Update {
                model: ModelKind::Issue,
                id: issue,
                fields: f,
            }],
            cx,
        );
        t.set_issue_milestone(issue, Some(beta), cx);
        // Idempotent: setting it again updates the same row.
        t.set_issue_milestone(issue, Some(beta), cx);
    });
    let links = fx
        .sync
        .read(|c| c.pool.all(ModelKind::IssueMilestone).count());
    assert_eq!(links, 1, "one deterministic link row per issue");
    view.read_with(vcx, |t, _| {
        let b = t
            .milestone_rows(project)
            .into_iter()
            .find(|m| m.id == beta)
            .unwrap();
        assert_eq!((b.issues.len(), b.total, b.done), (1, 1, 0));
        assert_eq!(t.milestone_of_issue(issue), Some(beta));
        let opts = t.milestone_options(Some(project));
        assert_eq!(opts.len(), 3, "none + two milestones");
        assert!(t.milestone_options(None).is_empty());
    });
    view.update(vcx, |t, cx| {
        t.toggle_milestone_done(beta, cx);
        t.set_issue_milestone(issue, None, cx);
    });
    view.read_with(vcx, |t, _| {
        let b = t
            .milestone_rows(project)
            .into_iter()
            .find(|m| m.id == beta)
            .unwrap();
        assert!(b.completed_at.is_some() && b.frac() == 1.);
        assert_eq!(t.milestone_of_issue(issue), None);
    });
}

#[gpui::test]
fn project_update_feed_sets_health(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    let project = new_project(&view, vcx);
    view.update_in(vcx, |t, window, cx| {
        t.open_update_dialog(project, window, cx);
        t.proj.u_health = 2;
        t.proj
            .summary
            .update(cx, |i, cx| i.set_text("Slipping a week", cx));
        t.submit_project_dialog(cx);
    });
    view.read_with(vcx, |t, _| {
        let ups = t.project_updates(project);
        assert_eq!(ups.len(), 1);
        assert_eq!(ups[0].body, "Slipping a week");
        assert_eq!(ups[0].author, t.me);
        let row = t
            .project_rows()
            .into_iter()
            .find(|r| r.id == project)
            .unwrap();
        assert_eq!(
            row.health,
            Some(ui::Health::OffTrack),
            "latest update drives the badge"
        );
    });
}

#[gpui::test]
fn save_view_dialog_creates_scoped_view_and_unsaved_changes_flow(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    // Nothing to save without a filter.
    view.update(vcx, |t, cx| {
        t.save_view(cx);
        assert!(t.proj.dlg.is_none());
    });
    view.update_in(vcx, |t, _, cx| {
        t.apply_filter(|f, _| f.priority = Some(1), cx);
        t.save_view(cx);
        assert!(matches!(t.proj.dlg, Some(Dlg::SaveView(None))));
        t.proj
            .name
            .update(cx, |i, cx| i.set_text("Urgent stuff", cx));
        t.proj.v_scope = crate::data::ViewScope::Workspace;
        t.submit_project_dialog(cx);
        assert!(t.proj.dlg.is_none());
        assert!(t.filter.is_empty(), "filters reset after saving");
    });
    let (vid, shared, team) = fx.sync.read(|c| {
        let r = c.pool.all(ModelKind::View).next().unwrap().clone();
        assert_eq!(r.str("name"), "Urgent stuff");
        (
            r.id,
            matches!(r.get("shared"), Some(Value::Bool(true))),
            r.id_field("team_id"),
        )
    });
    assert!(
        shared && team.is_none(),
        "workspace scope = shared without team"
    );
    view.read_with(vcx, |t, _| {
        assert_eq!(t.saved_views_for_sidebar().len(), 1);
    });

    // Open the view, add an ad-hoc filter: unsaved; revert clears it, save folds it in.
    view.update_in(vcx, |t, window, cx| {
        t.set_view(View::Saved(vid), window, cx);
        assert!(!t.view_has_unsaved());
        t.apply_filter(|f, _| f.unassigned = true, cx);
        assert!(t.view_has_unsaved());
        t.revert_view_changes(cx);
        assert!(!t.view_has_unsaved());
        t.apply_filter(|f, _| f.unassigned = true, cx);
        t.save_view_changes(cx);
        assert!(!t.view_has_unsaved());
    });
    let stored = fx.sync.read(|c| {
        c.pool
            .get(ModelKind::View, vid)
            .unwrap()
            .str("filter")
            .to_string()
    });
    assert_eq!(
        Filter::from_json(&stored).clauses.len(),
        2,
        "priority + unassigned"
    );

    // Rename + re-scope to personal, duplicate, delete.
    view.update(vcx, |t, cx| {
        t.update_saved_view(vid, "Mine".into(), crate::data::ViewScope::Personal, cx);
        let copy = t.duplicate_view(vid, cx).unwrap();
        t.delete_saved_view(vid, cx);
        assert!(t.sync.read(|c| c.pool.get(ModelKind::View, vid).is_none()));
        assert!(t.sync.read(|c| c.pool.get(ModelKind::View, copy).is_some()));
    });
}

#[gpui::test]
fn cycle_job_creates_cycles_rolls_over_and_is_idempotent(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let team = Uuid::from_u128(2);
    let td = today();
    let old = model::Cycle {
        id: Uuid::from_u128(700),
        team_id: team,
        number: 1,
        name: "Cycle 1".into(),
        starts_at: td - 20,
        ends_at: td - 7,
    };
    let rule = CycleRule {
        id: cycle_rule_id(team),
        team_id: team,
        cadence_weeks: 2,
        auto_start: true,
        cooldown_days: 0,
        rollover: true,
    };
    let issue = fx.issues[0];
    view.update(vcx, |t, cx| {
        let mut f = Fields::new();
        f.insert("cycle_id".into(), Value::Id(old.id));
        t.mutate(
            vec![
                Op::Insert {
                    model: ModelKind::Cycle,
                    id: old.id,
                    fields: old.to_fields(),
                },
                Op::Insert {
                    model: ModelKind::CycleRule,
                    id: rule.id,
                    fields: rule.to_fields(),
                },
                Op::Update {
                    model: ModelKind::Issue,
                    id: issue,
                    fields: f,
                },
            ],
            cx,
        );
    });
    let writes = view.update(vcx, |t, cx| t.run_cycle_job(true, cx));
    assert!(writes >= 3, "two new cycles and one move, got {writes}");
    let (cycle_of, cycles) = fx.sync.read(|c| {
        (
            c.pool
                .get(ModelKind::Issue, issue)
                .and_then(|r| r.id_field("cycle_id")),
            c.pool.all(ModelKind::Cycle).count(),
        )
    });
    assert_eq!(cycles, 3);
    let to = cycle_of.expect("issue rolled into a cycle");
    assert_ne!(to, old.id);
    let number = fx
        .sync
        .read(|c| c.pool.get(ModelKind::Cycle, to).map(|r| r.int("number")));
    assert_eq!(number, Some(2), "rolled into the cycle that covers today");
    assert_eq!(
        view.update(vcx, |t, cx| t.run_cycle_job(true, cx)),
        0,
        "second run is a no-op"
    );
}
