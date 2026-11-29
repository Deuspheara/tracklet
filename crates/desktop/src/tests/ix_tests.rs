//! Interaction polish flows on `TestAppContext`: undoable comment edits, toast Undo buttons, rows
//! leaving lists, breadcrumbs.
use super::*;
use crate::data::{Item, ViewScope};
use model::richtext;
use ui::TextInput;

fn comment_text(fx: &Fixture, id: Uuid) -> String {
    fx.sync.read(|c| {
        match c
            .pool
            .get(ModelKind::Comment, id)
            .and_then(|r| r.get("body"))
        {
            Some(Value::Bytes(b)) => richtext::to_plain(b),
            _ => String::new(),
        }
    })
}

/// There and not deleted.
fn issue_exists(fx: &Fixture, id: Uuid) -> bool {
    fx.sync
        .read(|c| crate::data::live_issue(&c.pool, id).is_some())
}

/// Open issue 0 with one comment of mine and its editor.
fn editing_a_comment(
    fx: &Fixture,
    view: &gpui::Entity<Tracklet>,
    vcx: &mut VisualTestContext,
) -> (Uuid, gpui::Entity<TextInput>) {
    let issue = fx.issues[0];
    let id = view
        .update(vcx, |t, cx| {
            t.add_comment_body(issue, richtext::from_plain("ship it today"), None, cx)
        })
        .unwrap();
    vcx.update(|window, cx| view.update(cx, |t, cx| t.open_detail(issue, window, cx)));
    vcx.update(|window, cx| view.update(cx, |t, cx| t.start_comment_edit(id, window, cx)));
    vcx.run_until_parked();
    let editor = view.read_with(vcx, |t, _| {
        t.detail.as_ref().unwrap().editing.clone().unwrap().1
    });
    (id, editor)
}

#[gpui::test]
fn comment_edit_is_undone_and_redone_from_the_keyboard(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let (id, editor) = editing_a_comment(&fx, &view, vcx);
    vcx.update(|_, cx| editor.update(cx, |i, cx| i.set_text("hold it today", cx)));
    vcx.update(|window, cx| view.update(cx, |t, cx| t.save_comment_edit(window, cx)));
    vcx.run_until_parked();
    assert_eq!(comment_text(&fx, id), "hold it today");
    vcx.simulate_keystrokes("cmd-z");
    assert_eq!(comment_text(&fx, id), "ship it today");
    vcx.simulate_keystrokes("cmd-shift-z");
    assert_eq!(comment_text(&fx, id), "hold it today");
}

#[gpui::test]
fn comment_save_and_undo_keep_text_that_arrived_meanwhile(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let (id, editor) = editing_a_comment(&fx, &view, vcx);
    // Another device appends while the editor is open.
    let body = fx.sync.read(|c| {
        match c
            .pool
            .get(ModelKind::Comment, id)
            .and_then(|r| r.get("body"))
        {
            Some(Value::Bytes(b)) => b.clone(),
            _ => vec![],
        }
    });
    let (update, _) = richtext::edit(&body, 13, 0, " (agreed)");
    fx.sync
        .with_core(|c| {
            c.mutate_untracked(
                vec![protocol::Op::LoroUpdate {
                    model: ModelKind::Comment,
                    id,
                    field: "body".into(),
                    update,
                }],
                0,
            )
        })
        .unwrap();
    vcx.update(|_, cx| editor.update(cx, |i, cx| i.set_text("hold it today", cx)));
    vcx.update(|window, cx| view.update(cx, |t, cx| t.save_comment_edit(window, cx)));
    vcx.run_until_parked();
    assert_eq!(comment_text(&fx, id), "hold it today (agreed)");
    vcx.simulate_keystrokes("cmd-z");
    assert_eq!(comment_text(&fx, id), "ship it today (agreed)");
}

#[gpui::test]
fn cmd_z_in_the_composer_undoes_its_text_not_the_last_change(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let issue = fx.issues[0];
    view.update(vcx, |t, cx| {
        t.set_field(&[issue], "priority", Value::Int(1), cx)
    });
    vcx.update(|window, cx| view.update(cx, |t, cx| t.open_detail(issue, window, cx)));
    let composer = view.read_with(vcx, |t, _| t.detail.as_ref().unwrap().comment.clone());
    vcx.update(|window, cx| crate::app::focus_input(&composer, window, cx));
    vcx.run_until_parked();
    vcx.simulate_input("hello");
    vcx.simulate_keystrokes("cmd-z");
    let text = composer.read_with(vcx, |i, _| i.text().to_string());
    assert_ne!(text, "hello", "the input undid its own text");
    let priority = fx
        .sync
        .read(|c| c.pool.get(ModelKind::Issue, issue).unwrap().int("priority"));
    assert_eq!(priority, 1, "the app change stays");
}

#[gpui::test]
fn a_press_anywhere_on_the_comment_box_starts_typing(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let issue = fx.issues[0];
    vcx.update(|window, cx| view.update(cx, |t, cx| t.open_detail(issue, window, cx)));
    vcx.run_until_parked();
    view.update(vcx, |t, cx| {
        t.detail.as_ref().unwrap().scroll.scroll_to_bottom();
        cx.notify();
    });
    vcx.run_until_parked();
    let card = vcx
        .update(|_, cx| ui::bounds_of(cx, "composer-card"))
        .expect("the comment box is drawn");
    // Its bottom left corner holds neither the words nor a button.
    let corner = gpui::point(card.left() + gpui::px(8.), card.bottom() - gpui::px(8.));
    vcx.simulate_click(corner, gpui::Modifiers::default());
    vcx.run_until_parked();
    vcx.simulate_input("hello");
    let composer = view.read_with(vcx, |t, _| t.detail.as_ref().unwrap().comment.clone());
    let text = composer.read_with(vcx, |i, _| i.text().to_string());
    assert_eq!(text, "hello");
}

#[gpui::test]
fn toast_undo_button_reverts_only_its_own_change(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let (a, b) = (fx.issues[0], fx.issues[1]);
    view.update(vcx, |t, cx| t.delete_issues(&[a], cx));
    let first = view.read_with(vcx, |t, _| t.toasts.last().unwrap().clone());
    assert_eq!(first.0, "1 issue deleted");
    view.read_with(vcx, |t, _| assert!(t.toast_undo_available(first.1)));
    view.update(vcx, |t, cx| t.delete_issues(&[b], cx));
    let second = view.read_with(vcx, |t, _| t.toasts.last().unwrap().1);
    view.update(vcx, |t, cx| {
        assert!(
            !t.toast_undo_available(first.1),
            "something newer is on top"
        );
        t.undo_from_toast(first.1, cx);
    });
    assert!(!issue_exists(&fx, a) && !issue_exists(&fx, b));
    view.update(vcx, |t, cx| t.undo_from_toast(second, cx));
    assert!(issue_exists(&fx, b), "restored");
    view.read_with(vcx, |t, _| {
        assert!(t.toasts.iter().all(|(_, at)| *at != second), "toast gone");
        assert!(
            t.toast_undo_available(first.1),
            "the older one is on top again"
        );
    });
}

fn leaving(view: &gpui::Entity<Tracklet>, vcx: &mut VisualTestContext) -> Vec<(usize, Uuid)> {
    view.read_with(vcx, |t, _| {
        t.items
            .iter()
            .enumerate()
            .filter_map(|(i, it)| match it {
                Item::Leaving(id) => Some((i, *id)),
                _ => None,
            })
            .collect()
    })
}

fn animate(view: &gpui::Entity<Tracklet>, vcx: &mut VisualTestContext, on: bool) {
    view.update(vcx, |t, _| t.exits.reduced = Some(!on));
}

fn wait_for_exit(vcx: &mut VisualTestContext) {
    vcx.executor()
        .advance_clock(crate::screens::shared::exit::exit_hold() * 2);
    vcx.run_until_parked();
}

#[gpui::test]
fn archived_row_stays_in_place_while_leaving_then_goes(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    animate(&view, vcx, true);
    let middle = fx.issues[1];
    let before = view.read_with(vcx, |t, _| t.items.clone());
    let at = before
        .iter()
        .position(|i| *i == Item::Issue(middle))
        .unwrap();
    vcx.simulate_keystrokes("j e");
    assert_eq!(leaving(&view, vcx), vec![(at, middle)]);
    view.read_with(vcx, |t, _| {
        assert_eq!(t.issue_count, 2);
        // Cursor positions skip the leaving row.
        for (n, id) in t.query.ids().iter().enumerate() {
            assert_eq!(t.items[t.issue_pos[n]], Item::Issue(*id));
        }
    });
    wait_for_exit(vcx);
    assert!(leaving(&view, vcx).is_empty());
    view.read_with(vcx, |t, _| assert_eq!(t.items.len(), before.len() - 1));
}

#[gpui::test]
fn archiving_with_e_offers_undo_in_a_toast(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    let before = view.read_with(vcx, |t, _| t.items.clone());
    vcx.simulate_keystrokes("e");
    let at = view.read_with(vcx, |t, _| {
        let (message, at) = t.toasts.last().expect("a toast").clone();
        assert_eq!(message, "1 issue archived");
        assert!(t.toast_undo_available(at));
        at
    });
    view.update(vcx, |t, cx| t.undo_from_toast(at, cx));
    view.read_with(vcx, |t, _| assert_eq!(t.items, before));
}

#[gpui::test]
fn rows_removed_by_someone_else_fade_too(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    animate(&view, vcx, true);
    // The rows have to be on screen once: a deleted one is drawn from its last drawing.
    redraw(&view, vcx);
    let (deleted, archived) = (fx.issues[0], fx.issues[1]);
    let remote = vec![
        protocol::Op::Delete {
            model: ModelKind::Issue,
            id: deleted,
        },
        protocol::Op::Archive {
            model: ModelKind::Issue,
            id: archived,
        },
    ];
    fx.sync
        .with_core(|c| c.mutate_untracked(remote, 0))
        .unwrap();
    view.update(vcx, |t, cx| t.on_data(cx));
    let ids: Vec<Uuid> = leaving(&view, vcx).iter().map(|x| x.1).collect();
    assert_eq!(ids.len(), 2, "{ids:?}");
    assert!(ids.contains(&deleted) && ids.contains(&archived));
    redraw(&view, vcx);
    wait_for_exit(vcx);
    assert!(leaving(&view, vcx).is_empty());
}

#[gpui::test]
fn undo_during_an_exit_brings_the_row_back_once(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    animate(&view, vcx, true);
    let before = view.read_with(vcx, |t, _| t.items.clone());
    view.update(vcx, |t, cx| t.delete_issues(&fx.issues[..2], cx));
    assert_eq!(leaving(&view, vcx).len(), 2);
    vcx.simulate_keystrokes("cmd-z");
    view.read_with(vcx, |t, _| assert_eq!(t.items, before));
    wait_for_exit(vcx);
    view.read_with(vcx, |t, _| assert_eq!(t.items, before));
}

#[gpui::test]
fn removals_are_instant_with_reduced_motion_or_in_bulk(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot_n(cx, 60);
    animate(&view, vcx, false);
    view.update(vcx, |t, cx| t.delete_issues(&fx.issues[..1], cx));
    assert!(leaving(&view, vcx).is_empty());
    animate(&view, vcx, true);
    view.update(vcx, |t, cx| t.archive_issues(&fx.issues[1..], false, cx));
    assert!(leaving(&view, vcx).is_empty(), "more than the cap");
}

#[gpui::test]
fn board_and_other_views_survive_an_exit(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    animate(&view, vcx, true);
    let team = Uuid::from_u128(2);
    vcx.update(|window, cx| view.update(cx, |t, cx| t.set_view(View::Board(team), window, cx)));
    view.update(vcx, |t, cx| t.delete_issues(&fx.issues[..1], cx));
    vcx.run_until_parked();
    assert_eq!(leaving(&view, vcx).len(), 1);
    // Leaving the view drops the stand-in.
    vcx.update(|window, cx| view.update(cx, |t, cx| t.set_view(View::MyIssues, window, cx)));
    assert!(leaving(&view, vcx).is_empty());
}

#[gpui::test]
fn archiving_a_notification_advances_and_undo_restores_it(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    animate(&view, vcx, true);
    let ids: Vec<Uuid> = (0..3).map(|i| Uuid::from_u128(5000 + i)).collect();
    let ops = ids
        .iter()
        .enumerate()
        .map(|(i, id)| protocol::Op::Insert {
            model: ModelKind::Notification,
            id: *id,
            fields: Notification {
                id: *id,
                user_id: fx.me,
                kind: 0,
                issue_id: Some(fx.issues[i]),
                actor_id: fx.me,
                read_at: None,
                created_at: 1000 - i as i64,
            }
            .to_fields(),
        })
        .collect();
    fx.sync.with_core(|c| c.mutate_untracked(ops, 0)).unwrap();
    vcx.update(|window, cx| {
        view.update(cx, |t, cx| {
            t.set_view(View::Inbox, window, cx);
            t.on_data(cx);
        })
    });
    view.update(vcx, |t, cx| t.select_notification(ids[0], cx));
    vcx.simulate_keystrokes("e");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.inbox, ids[1..]);
        assert_eq!(t.inbox_ui.sel, Some(ids[1]), "cursor advanced");
    });
    wait_for_exit(vcx);
    // Archived on another device: the row leaves the same way.
    let other = ids[2];
    let state = model::NotificationState {
        id: model::notification_state_id(other),
        user_id: fx.me,
        notification_id: other,
        snoozed_until: None,
        archived_at: Some(1),
    };
    let op = protocol::Op::Insert {
        model: ModelKind::NotificationState,
        id: state.id,
        fields: state.to_fields(),
    };
    fx.sync
        .with_core(|c| c.mutate_untracked(vec![op], 0))
        .unwrap();
    view.update(vcx, |t, cx| t.on_data(cx));
    view.read_with(vcx, |t, _| {
        assert_eq!(t.inbox, ids[1..2]);
        assert_eq!(t.inbox_ui.leaving_len(), 1);
    });
    wait_for_exit(vcx);
    fx.sync
        .with_core(|c| {
            c.mutate_untracked(
                vec![protocol::Op::Delete {
                    model: ModelKind::NotificationState,
                    id: state.id,
                }],
                0,
            )
        })
        .unwrap();
    view.update(vcx, |t, cx| t.on_data(cx));
    // One press: reading the next notification is not an undo step.
    vcx.simulate_keystrokes("cmd-z");
    view.read_with(vcx, |t, _| assert_eq!(t.inbox, ids));
}

/// A few frames: a popover measures its trigger, then takes focus.
fn redraw(view: &gpui::Entity<Tracklet>, vcx: &mut VisualTestContext) {
    for _ in 0..4 {
        view.update(vcx, |_, cx| cx.notify());
        vcx.run_until_parked();
    }
}

#[gpui::test]
fn saved_view_breadcrumbs_lead_to_the_team_its_views_and_other_views(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    let team = Uuid::from_u128(2);
    let saved = view
        .update(vcx, |t, cx| {
            t.save_view_as("Mine".into(), ViewScope::Team, cx)
        })
        .unwrap();
    let other = view
        .update(vcx, |t, cx| {
            t.save_view_as("Zed".into(), ViewScope::Personal, cx)
        })
        .unwrap();
    vcx.update(|window, cx| {
        view.update(cx, |t, cx| {
            t.on_data(cx);
            t.set_view(View::Saved(saved), window, cx)
        })
    });
    vcx.run_until_parked();
    let crumbs = view.read_with(vcx, |t, _| t.breadcrumbs());
    let labels: Vec<&str> = crumbs.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(labels, ["Eng", "Views", "Mine"]);
    // The view's name opens the switcher; the keyboard picks another one.
    let go = crumbs[2].go.clone();
    vcx.update(|window, cx| view.update(cx, |t, cx| t.follow_crumb(&go, window, cx)));
    redraw(&view, vcx);
    view.read_with(vcx, |t, _| assert!(t.picker.is_some()));
    vcx.simulate_keystrokes("down enter");
    view.read_with(vcx, |t, _| {
        assert!(t.picker.is_none());
        assert_eq!(t.view, View::Saved(other));
    });
    // The parents lead to the team's views and to the team.
    let go = crumbs[1].go.clone();
    vcx.update(|window, cx| view.update(cx, |t, cx| t.follow_crumb(&go, window, cx)));
    view.read_with(vcx, |t, _| assert_eq!(t.view, View::TeamViews(team)));
    let go = crumbs[0].go.clone();
    vcx.update(|window, cx| view.update(cx, |t, cx| t.follow_crumb(&go, window, cx)));
    view.read_with(vcx, |t, _| assert_eq!(t.view, View::Team(team)));
}
