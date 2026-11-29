//! Recurring issues in the app: from the composer, from an existing issue, and changed or
//! stopped in team settings.
//!
//! Depends on: `tests` (offline fixture of three Todo issues).
use super::boot;
use crate::app::PickerKind;
use crate::data::{SettingsPage, today};
use gpui::{TestAppContext, VisualTestContext};
use model::*;
use uuid::Uuid;

const TEAM: Uuid = Uuid::from_u128(2);
type App = gpui::Entity<crate::app::Tracklet>;

fn due(view: &App, vcx: &mut VisualTestContext, issue: Uuid) -> Option<i64> {
    view.read_with(vcx, |t, _| {
        t.sync.read(|c| {
            c.pool
                .get(ModelKind::Issue, issue)
                .and_then(|r| r.get("due_date").and_then(Value::as_int))
        })
    })
}

fn press(vcx: &mut VisualTestContext, keys: &str) {
    for k in keys.split(' ') {
        vcx.simulate_keystrokes(k);
        vcx.run_until_parked();
    }
}

#[gpui::test]
fn the_composer_files_a_repeating_issue(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    view.update_in(vcx, |t, window, cx| t.open_create(None, window, cx));
    vcx.run_until_parked();
    view.update_in(vcx, |t, window, cx| {
        t.open_picker(PickerKind::Recurrence, window, cx)
    });
    vcx.run_until_parked();
    vcx.simulate_input("Every week");
    vcx.run_until_parked();
    press(vcx, "enter");
    view.update_in(vcx, |t, window, cx| {
        assert_eq!(t.create.as_ref().and_then(|c| c.repeat), Some((1, 1)));
        t.submit_create("Water the plants".into(), window, cx);
    });
    vcx.run_until_parked();
    let rules = view.read_with(vcx, |t, _| t.recurrences(TEAM));
    let [rule] = &rules[..] else {
        panic!("one rule: {rules:?}")
    };
    assert_eq!(
        (rule.title.as_str(), rule.unit, rule.every),
        ("Water the plants", RECUR_WEEK, 1)
    );
    assert_eq!(rule.last_due, today() + 7);
    let filed = view.read_with(vcx, |t, _| {
        t.sync.read(|c| {
            c.pool
                .all(ModelKind::Issue)
                .find(|r| r.str("title") == "Water the plants")
                .map(|r| r.id)
        })
    });
    assert_eq!(due(&view, vcx, filed.expect("filed")), Some(today() + 7));
}

#[gpui::test]
fn an_issue_is_made_recurring_then_changed_and_stopped_in_settings(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let issue = fx.issues[0];
    view.update(vcx, |t, cx| t.set_due_date(&[issue], Some(today() + 3), cx));
    view.update(vcx, |t, cx| t.make_recurring(issue, (RECUR_MONTH, 1), cx));
    vcx.run_until_parked();
    assert_eq!(due(&view, vcx, issue), Some(today() + 3), "kept");
    let id = view.read_with(vcx, |t, _| t.recurrences(TEAM)[0].id);
    view.update_in(vcx, |t, window, cx| {
        t.open_settings_page(SettingsPage::Teams, window, cx);
        t.settings.team_sel = Some(TEAM);
        t.settings_seed(cx);
        t.open_recurrence_dialog(TEAM, id, window, cx);
        // A date before the current occurrence is refused.
        t.settings
            .date
            .input
            .update(cx, |i, cx| i.set_text("2020-01-01", cx));
        t.submit_settings_dialog(cx);
        assert!(t.settings.error.is_some());
        let next = crate::screens::projects::iso_day(today() + 40);
        t.settings
            .date
            .input
            .update(cx, |i, cx| i.set_text(&next, cx));
        t.settings
            .name
            .input
            .update(cx, |i, cx| i.set_text("Renamed", cx));
        t.submit_settings_dialog(cx);
        assert!(t.settings.dialog.is_none());
    });
    vcx.run_until_parked();
    view.read_with(vcx, |t, _| {
        let r = &t.recurrences(TEAM)[0];
        assert_eq!((r.title.as_str(), r.anchor), ("Renamed", today() + 40));
        assert_eq!(r.last_due, today() + 3);
    });
    view.update(vcx, |t, cx| t.stop_recurrence(id, cx));
    vcx.run_until_parked();
    view.read_with(vcx, |t, _| assert!(t.recurrences(TEAM).is_empty()));
    assert_eq!(due(&view, vcx, issue), Some(today() + 3));
}
