//! Capture states used by the layout QA sweep and the layout probes: toasts with Undo, a crowded
//! filter bar and a keyboard cursor far to the right of the board.
//!
//! Owns: `qa_state`. Called from `routes`. Not allowed: window creation or saving.
use crate::app::Tracklet;
use crate::data::{Clause, FilterField, Val};
use gpui::Context;

/// Apply one QA state; false when `state` is not one of ours.
pub(super) fn qa_state(t: &mut Tracklet, state: &str, cx: &mut Context<Tracklet>) -> bool {
    match state {
        // Two changes in a row: two toasts, Undo on the newest.
        "toast-undo" => {
            let ids: Vec<_> = t.query.ids().iter().copied().take(2).collect();
            for id in ids {
                t.archive_issues(&[id], false, cx);
            }
        }
        "filter-many" => crowd_filters(t, cx),
        "board-kbd" => {
            for _ in 0..4 {
                t.move_board_cursor(1, 0, cx);
            }
            t.move_board_cursor(0, 3, cx);
        }
        _ => return false,
    }
    true
}

/// Seven chips with long values that still match something.
pub(crate) fn crowd_filters(t: &mut Tracklet, cx: &mut Context<Tracklet>) {
    let l = t.lookup.clone();
    let mut users: Vec<_> = l.users.keys().copied().collect();
    users.sort();
    let mut labels: Vec<_> = l.labels.keys().copied().collect();
    labels.sort();
    let people: Vec<Val> = users.iter().copied().map(Val::Id).collect();
    let projects: Vec<Val> = l.projects.iter().map(|p| Val::Id(p.id)).collect();
    t.apply_filter(
        |f, _| {
            f.clauses = vec![
                Clause::new(FilterField::Status, (0..4).map(Val::Int).collect()),
                Clause::new(FilterField::Assignee, [people, vec![Val::Unset]].concat()),
                Clause::new(FilterField::Priority, (0..5).map(Val::Int).collect()),
                Clause::new(FilterField::Creator, vec![Val::Me]),
                Clause::new(FilterField::Project, [projects, vec![Val::Unset]].concat()),
                Clause::new(
                    FilterField::Label,
                    labels
                        .into_iter()
                        .map(Val::Id)
                        .chain([Val::Unset])
                        .collect(),
                ),
                Clause::new(FilterField::Due, vec![Val::Text("none".into())]),
            ];
        },
        cx,
    );
}
