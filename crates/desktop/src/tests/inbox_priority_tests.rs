//! The inbox's Priority tab and its rule, filtering by who acted, and "remind me".
//!
//! Depends on: `popover_tests` (scene boot), harness fixture `default`.
use super::popover_tests::{boot_scene, serial, settle};
use crate::app::PickerKind;
use crate::data::{InboxTab, View};
use crate::screens::{ActorPick, InboxFilters};
use gpui::TestAppContext;
use model::*;
use std::collections::BTreeSet;
use uuid::Uuid;

#[gpui::test]
fn priority_and_other_split_the_inbox_by_the_rule(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    view.update_in(vcx, |t, w, cx| t.set_view(View::Inbox, w, cx));
    settle(&view, vcx, false);
    view.update(vcx, |t, cx| {
        let set = |ids: Vec<Uuid>| ids.into_iter().collect::<BTreeSet<_>>();
        let all = set(t.inbox.clone());
        assert!(!all.is_empty(), "the fixture has notifications");
        t.change_priority_rule(
            |r| {
                r.kinds = BTreeSet::from([1]);
                r.urgent = false;
            },
            cx,
        );
        t.set_inbox_tab(InboxTab::Priority, cx);
        let first = set(t.inbox.clone());
        t.set_inbox_tab(InboxTab::Other, cx);
        let rest = set(t.inbox.clone());
        assert!(first.is_disjoint(&rest));
        assert_eq!(first.union(&rest).copied().collect::<BTreeSet<_>>(), all);
        let kinds = |ids: &BTreeSet<Uuid>| {
            t.sync.read(|c| {
                ids.iter()
                    .filter_map(|i| c.pool.get(ModelKind::Notification, *i))
                    .map(|r| r.int("kind"))
                    .collect::<BTreeSet<_>>()
            })
        };
        assert!(kinds(&first).iter().all(|k| *k == 1));
        assert!(!kinds(&rest).contains(&1));
        // From agents only: everything shown has an agent behind it.
        t.set_inbox_tab(InboxTab::All, cx);
        t.inbox_ui.filters = InboxFilters {
            actor: Some(ActorPick::Agents),
            ..Default::default()
        };
        t.rebuild_inbox();
        let agents = t.inbox.iter().all(|n| {
            let actor = t.sync.read(|c| {
                c.pool
                    .get(ModelKind::Notification, *n)
                    .and_then(|r| r.id_field("actor_id"))
            });
            actor.is_some_and(|a| t.lookup.users.get(&a).is_some_and(|u| u.is_agent))
        });
        assert!(agents && t.inbox.len() < all.len());
    });
}

#[gpui::test]
fn a_reminder_is_set_and_removed_from_the_picker(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let issue = view.update_in(vcx, |t, w, cx| {
        let id = *t.query.ids().first().expect("an issue");
        t.open_detail(id, w, cx);
        id
    });
    settle(&view, vcx, false);
    let ask = |vcx: &mut gpui::VisualTestContext| {
        view.update_in(vcx, |t, w, cx| t.open_picker(PickerKind::Reminder, w, cx));
        settle(&view, vcx, false);
    };
    ask(vcx);
    vcx.simulate_input("Tomorrow");
    settle(&view, vcx, false);
    vcx.simulate_keystrokes("enter");
    settle(&view, vcx, false);
    let set = view.read_with(vcx, |t, _| t.reminder_of(issue));
    assert!(set.is_some_and(|at| at > crate::data::display_now_ms()));
    ask(vcx);
    vcx.simulate_input("Remove");
    settle(&view, vcx, false);
    vcx.simulate_keystrokes("enter");
    settle(&view, vcx, false);
    view.read_with(vcx, |t, _| assert_eq!(t.reminder_of(issue), None));
}

#[gpui::test]
fn email_choices_are_one_synced_row_of_mine(cx: &mut TestAppContext) {
    let _g = serial();
    let (fx, view, vcx) = boot_scene(cx, (1440., 900.));
    view.update(vcx, |t, cx| {
        assert!(!t.email_prefs().enabled, "off until asked");
        t.set_email_prefs(|p| p.enabled = true, cx);
        t.set_email_prefs(|p| p.kinds ^= 1 << 3, cx);
    });
    let rows = fx.sync.read(|c| c.pool.all(ModelKind::EmailPrefs).count());
    assert_eq!(rows, 1);
    view.read_with(vcx, |t, _| {
        let p = t.email_prefs();
        assert!(p.enabled && p.digest);
        assert_eq!(p.kinds, EMAIL_KINDS_DEFAULT | (1 << 3));
    });
}
