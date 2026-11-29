//! "Last updated" and "time in status" on a real list: ordering and filtering follow the server's
//! activity rows as they change, and the status hover lists the time spent in each status.
//!
//! Depends on: `tests` (offline fixture of Todo issues).
use super::{Fixture, boot};
use crate::app::*;
use crate::data::*;
use gpui::{TestAppContext, VisualTestContext};
use model::*;
use uuid::Uuid;

const DAY: i64 = 86_400_000;

fn put(fx: &Fixture, model: ModelKind, id: Uuid, fields: Fields) {
    fx.sync
        .with_core(|c| c.pool.set(Row::new(model, id, fields)));
}

/// What the server would send after a change to `issue`; times are ages in days.
fn activity(
    fx: &Fixture,
    view: &gpui::Entity<Tracklet>,
    vcx: &mut VisualTestContext,
    issue: Uuid,
    (updated, held): (i64, i64),
) {
    let now = display_now_ms();
    let id = issue_activity_id(issue);
    let mut f = Fields::new();
    f.insert("id".into(), Value::Id(id));
    f.insert("issue_id".into(), Value::Id(issue));
    f.insert("updated_at".into(), Value::Int(now - updated * DAY));
    f.insert("state_since".into(), Value::Int(now - held * DAY));
    put(fx, ModelKind::IssueActivity, id, f);
    view.update(vcx, |t, cx| t.on_data(cx));
}

fn shown(view: &gpui::Entity<Tracklet>, vcx: &mut VisualTestContext) -> Vec<Uuid> {
    view.read_with(vcx, |t, _| t.query.ids().to_vec())
}

fn order(view: &gpui::Entity<Tracklet>, vcx: &mut VisualTestContext, by: OrderBy) {
    view.update(vcx, |t, cx| {
        t.fx.display.ordering = by;
        t.fx.display.props.updated = true;
        t.fx.display.props.time_in_status = true;
        t.rebuild_query(cx);
        cx.notify();
    });
    vcx.run_until_parked();
}

#[gpui::test]
fn lists_reorder_as_issues_change(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let [a, b, c] = fx.issues[..] else {
        panic!("three issues")
    };
    for (issue, times) in [(a, (3, 1)), (b, (2, 30)), (c, (9, 9))] {
        activity(&fx, &view, vcx, issue, times);
    }
    order(&view, vcx, OrderBy::Updated);
    assert_eq!(shown(&view, vcx), [b, a, c]);
    activity(&fx, &view, vcx, c, (0, 9));
    assert_eq!(shown(&view, vcx), [c, b, a], "the changed issue moved up");
    order(&view, vcx, OrderBy::TimeInStatus);
    assert_eq!(shown(&view, vcx), [b, c, a], "longest in its status first");
}

#[gpui::test]
fn the_time_in_status_filter_follows_status_changes(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let [a, b, c] = fx.issues[..] else {
        panic!("three issues")
    };
    for (issue, times) in [(a, (0, 1)), (b, (0, 30)), (c, (0, 8))] {
        activity(&fx, &view, vcx, issue, times);
    }
    view.update(vcx, |t, cx| {
        t.filter = Filter {
            clauses: vec![Clause::new(FilterField::TimeInStatus, vec![Val::Int(7)])],
            ..Default::default()
        };
        t.rebuild_query(cx);
    });
    assert_eq!(shown(&view, vcx), [b, c]);
    activity(&fx, &view, vcx, b, (0, 0));
    assert_eq!(shown(&view, vcx), [c], "its status just changed");
    // The clause survives being saved with a view.
    let json = view.read_with(vcx, |t, _| t.filter.to_json());
    let back = Filter::from_json(&json);
    assert_eq!(back.clauses[0].field, FilterField::TimeInStatus);
    assert_eq!(back.clauses[0].vals, [Val::Int(7)]);
}

#[gpui::test]
fn the_status_hover_lists_the_time_in_each_status(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let issue = fx.issues[0];
    let names = |view: &gpui::Entity<Tracklet>, vcx: &mut VisualTestContext| {
        view.read_with(vcx, |t, _| {
            t.status_times(issue)
                .into_iter()
                .map(|(name, _)| name.to_string())
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(names(&view, vcx), ["Todo"]);
    let id = Uuid::from_u128(9000);
    let mut f = Fields::new();
    f.insert("id".into(), Value::Id(id));
    f.insert("issue_id".into(), Value::Id(issue));
    f.insert("field".into(), Value::Str("state_id".into()));
    f.insert("from_value".into(), Value::Str(fx.states[0].to_string()));
    f.insert("to_value".into(), Value::Str(fx.states[1].to_string()));
    f.insert("created_at".into(), Value::Int(display_now_ms() - 2 * DAY));
    put(&fx, ModelKind::IssueHistory, id, f);
    view.update(vcx, |t, cx| t.on_data(cx));
    assert_eq!(names(&view, vcx), ["Backlog", "Todo"]);
    let held = view.read_with(vcx, |t, _| t.status_times(issue)[1].1.to_string());
    assert_eq!(held, "2d");
}
