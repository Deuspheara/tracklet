//! The triage queue: what the page and the other lists show, and accept, decline, duplicate and
//! snooze from the keyboard, with their comment and the priority rule.
//!
//! Depends on: `tests` (offline fixture of three Todo issues).
use super::{Fixture, boot};
use crate::app::{Overlay, TriageAction};
use crate::data::View;
use gpui::{TestAppContext, VisualTestContext};
use model::*;
use uuid::Uuid;

const TEAM: Uuid = Uuid::from_u128(2);

/// Switch triage on and put the first `n` issues in the queue.
fn queue(
    fx: &Fixture,
    view: &gpui::Entity<crate::app::Tracklet>,
    vcx: &mut VisualTestContext,
    n: usize,
) {
    view.update(vcx, |t, cx| {
        t.set_triage_rule(TEAM, |r| r.enabled = true, cx)
    });
    for &issue in &fx.issues[..n] {
        let row = IssueTriage {
            id: issue_triage_id(issue),
            team_id: TEAM,
            issue_id: issue,
            snoozed_until: None,
        };
        // As the server sends it, so that undoing its removal can bring it back.
        let mut mark = Row::new(ModelKind::IssueTriage, row.id, row.to_fields());
        mark.groups = vec![TEAM];
        fx.sync.with_core(|c| c.install_lazy(vec![mark]));
    }
    view.update(vcx, |t, cx| t.on_data(cx));
    vcx.run_until_parked();
}

fn listed(view: &gpui::Entity<crate::app::Tracklet>, vcx: &mut VisualTestContext) -> Vec<Uuid> {
    let mut ids = view.read_with(vcx, |t, _| t.query.ids().to_vec());
    ids.sort();
    ids
}

/// Let the confirm dialog finish leaving, which hands the keyboard back.
fn dialog_gone(view: &gpui::Entity<crate::app::Tracklet>, vcx: &mut VisualTestContext) {
    std::thread::sleep(ui::motion::BASE * 2);
    for _ in 0..3 {
        view.update(vcx, |_, cx| cx.notify());
        vcx.run_until_parked();
    }
}

fn state(fx: &Fixture, issue: Uuid) -> Uuid {
    super::state_of(fx, issue).expect("a status")
}

fn waiting(fx: &Fixture, issue: Uuid) -> bool {
    fx.sync.read(|c| {
        c.pool
            .get(ModelKind::IssueTriage, issue_triage_id(issue))
            .is_some()
    })
}

#[gpui::test]
fn queued_issues_show_in_triage_only_unless_a_filter_asks(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    queue(&fx, &view, vcx, 2);
    assert_eq!(listed(&view, vcx), [fx.issues[2]]);
    vcx.simulate_keystrokes("g t");
    vcx.run_until_parked();
    view.read_with(vcx, |t, _| assert!(t.view == View::Triage(TEAM)));
    assert_eq!(listed(&view, vcx), fx.issues[..2]);
    view.update_in(vcx, |t, window, cx| {
        t.set_view(View::Team(TEAM), window, cx);
        t.apply_filter(
            |f, _| {
                f.clauses = vec![crate::data::Clause::new(
                    crate::data::FilterField::Triage,
                    vec![crate::data::Val::Text("in".into())],
                )]
            },
            cx,
        );
    });
    assert_eq!(listed(&view, vcx), fx.issues[..2], "asked for");
}

#[gpui::test]
fn accept_with_a_comment_and_decline_leave_the_queue_and_undo(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    queue(&fx, &view, vcx, 2);
    vcx.simulate_keystrokes("g t");
    vcx.run_until_parked();
    let first = view.read_with(vcx, |t, _| t.current_id().expect("a row"));
    vcx.simulate_keystrokes("2");
    vcx.run_until_parked();
    vcx.simulate_input("not **now**");
    vcx.simulate_keystrokes("enter");
    vcx.run_until_parked();
    assert!(!waiting(&fx, first));
    assert_eq!(state(&fx, first), fx.states[4], "canceled");
    let said = fx.sync.read(|c| {
        c.pool
            .by_index(ModelKind::Comment, "issue_id", first)
            .count()
    });
    assert_eq!(said, 1);
    dialog_gone(&view, vcx);
    vcx.simulate_keystrokes("cmd-z");
    assert!(waiting(&fx, first), "back in the queue");
    assert_eq!(state(&fx, first), fx.states[1]);
    view.update(vcx, |t, cx| t.on_data(cx));
    vcx.simulate_keystrokes("1");
    vcx.run_until_parked();
    vcx.simulate_keystrokes("enter");
    vcx.run_until_parked();
    assert_eq!(listed(&view, vcx).len(), 1);
}

#[gpui::test]
fn snoozing_hides_until_asked_and_a_required_priority_holds_issues_back(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    queue(&fx, &view, vcx, 1);
    let only = fx.issues[0];
    view.update(vcx, |t, cx| {
        t.set_triage_rule(TEAM, |r| r.require_priority = true, cx)
    });
    vcx.simulate_keystrokes("g t");
    vcx.run_until_parked();
    view.update_in(vcx, |t, window, cx| {
        t.begin_triage(TriageAction::Accept, window, cx);
        assert!(t.proj.dlg.is_none(), "a priority first");
        assert!(t.overlay == Overlay::Picker);
        t.close_picker(window, cx);
    });
    vcx.simulate_keystrokes("h");
    vcx.run_until_parked();
    vcx.simulate_keystrokes("enter");
    vcx.run_until_parked();
    assert!(waiting(&fx, only), "snoozed issues stay queued");
    assert!(listed(&view, vcx).is_empty());
    view.update(vcx, |t, cx| t.toggle_triage_snoozed(cx));
    assert_eq!(listed(&view, vcx), [only]);
}

#[gpui::test]
fn marking_a_duplicate_picks_the_original_and_leaves_the_queue(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    queue(&fx, &view, vcx, 1);
    let (dup, original) = (fx.issues[0], fx.issues[2]);
    vcx.simulate_keystrokes("g t");
    vcx.run_until_parked();
    vcx.simulate_keystrokes("m m");
    vcx.run_until_parked();
    view.read_with(vcx, |t, _| assert!(t.overlay == Overlay::Picker));
    vcx.simulate_input("ENG-3");
    vcx.simulate_keystrokes("enter");
    vcx.run_until_parked();
    vcx.simulate_keystrokes("enter");
    vcx.run_until_parked();
    assert!(!waiting(&fx, dup));
    assert_eq!(state(&fx, dup), fx.states[4]);
    view.read_with(vcx, |t, _| {
        let relations = t.relations_of(dup);
        assert!(relations.iter().any(|r| r.2 == original));
    });
}
