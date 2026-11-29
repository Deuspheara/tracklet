//! Reaction flows on `TestAppContext`: the picker from the keyboard (search, grid cursor, pick,
//! Esc, no shortcut underneath), chips by click and keyboard, undo, and comment deletion.
use super::typing_tests::TYPED;
use super::*;
use gpui::{Focusable as _, Modifiers};

/// My reactions as (comment, emoji), sorted.
fn mine(fx: &Fixture) -> Vec<(Option<Uuid>, String)> {
    let mut v: Vec<_> = fx.sync.read(|c| {
        c.pool
            .all(ModelKind::Reaction)
            .filter(|r| r.id_field("user_id") == Some(fx.me))
            .map(|r| (r.id_field("comment_id"), r.str("emoji").to_string()))
            .collect()
    });
    v.sort();
    v
}

struct Picker {
    query: String,
    current: String,
    focused: bool,
}

fn picker(view: &gpui::Entity<Tracklet>, vcx: &mut VisualTestContext) -> Option<Picker> {
    vcx.update(|window, cx| {
        let open = view.read(cx).detail.as_ref()?.reaction_picker.as_ref()?;
        let p = open.picker.read(cx);
        Some(Picker {
            query: p.query(cx),
            current: p.current().map(|e| e.to_string()).unwrap_or_default(),
            focused: p.focus_handle(cx).is_focused(window),
        })
    })
}

fn click(key: &str, vcx: &mut VisualTestContext) {
    vcx.run_until_parked();
    let at = vcx
        .update(|_, cx| ui::bounds_of(cx, key))
        .unwrap_or_else(|| panic!("no element {key}"))
        .center();
    vcx.simulate_click(at, Modifiers::default());
    vcx.run_until_parked();
}

#[gpui::test]
fn shortcut_opens_the_picker_and_enter_toggles(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    vcx.simulate_keystrokes("enter shift-r");
    let p = picker(&view, vcx).expect("picker open");
    assert!(p.focused, "the search field has focus");
    assert_eq!(p.current, "👍");
    // second cell of the first row, then back
    vcx.simulate_keystrokes("right");
    assert_eq!(picker(&view, vcx).unwrap().current, "👎");
    vcx.simulate_keystrokes("left down");
    assert_ne!(picker(&view, vcx).unwrap().current, "👍");
    vcx.simulate_keystrokes("up");
    assert_eq!(picker(&view, vcx).unwrap().current, "👍");
    // Tab stays inside and steps the cursor
    vcx.simulate_keystrokes("tab tab shift-tab");
    let p = picker(&view, vcx).unwrap();
    assert!(p.focused);
    assert_eq!(p.current, "👎");
    vcx.simulate_input("rocket");
    assert_eq!(picker(&view, vcx).unwrap().current, "🚀");
    vcx.simulate_keystrokes("enter");
    assert!(picker(&view, vcx).is_none(), "picking closes");
    assert_eq!(mine(&fx), vec![(None, "🚀".to_string())]);
    assert!(fx.sync.status().pending >= 1, "queued in the outbox");
    // the picked emoji leads the recents; picking it again takes the reaction back
    vcx.simulate_keystrokes("shift-r");
    assert_eq!(picker(&view, vcx).unwrap().current, "🚀");
    vcx.simulate_keystrokes("enter");
    assert!(mine(&fx).is_empty());
    vcx.simulate_keystrokes("cmd-z");
    assert_eq!(mine(&fx).len(), 1, "undo puts it back");
    vcx.simulate_keystrokes("cmd-z");
    assert!(mine(&fx).is_empty());
}

#[gpui::test]
fn picker_search_takes_letters_and_escape_restores_focus(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    vcx.simulate_keystrokes("enter shift-r");
    let open = view.read_with(vcx, |t, _| t.detail.as_ref().unwrap().id);
    let before: Vec<_> = fx.issues.iter().map(|i| state_of(&fx, *i)).collect();
    vcx.simulate_input(TYPED);
    assert_eq!(picker(&view, vcx).unwrap().query, TYPED);
    view.read_with(vcx, |t, _| {
        assert_eq!(t.detail.as_ref().map(|d| d.id), Some(open));
        assert!(t.overlay == Overlay::None && t.create.is_none() && !t.help.open);
    });
    // nothing matches: Enter does nothing
    vcx.simulate_keystrokes("enter");
    assert!(picker(&view, vcx).is_some() && mine(&fx).is_empty());
    assert_eq!(
        before,
        fx.issues
            .iter()
            .map(|i| state_of(&fx, *i))
            .collect::<Vec<_>>()
    );
    vcx.simulate_keystrokes("escape");
    assert!(picker(&view, vcx).is_none());
    view.read_with(vcx, |t, _| assert!(t.detail.is_some(), "issue stays open"));
    vcx.simulate_keystrokes("s");
    view.read_with(vcx, |t, _| {
        assert!(t.overlay == Overlay::Picker, "shortcuts work again")
    });
}

#[gpui::test]
fn another_overlay_dismisses_the_picker_and_keeps_the_focus(cx: &mut TestAppContext) {
    let (_fx, view, vcx) = boot(cx);
    // Focus-change listeners only run in an active window.
    vcx.update(|window, _| window.activate_window());
    vcx.simulate_keystrokes("enter shift-r");
    vcx.run_until_parked();
    vcx.simulate_keystrokes("cmd-k");
    vcx.run_until_parked();
    assert!(picker(&view, vcx).is_none());
    vcx.simulate_input("inbox");
    view.read_with(vcx, |t, cx| {
        assert!(t.overlay == Overlay::Palette);
        assert_eq!(t.palette.read(cx).text(), "inbox");
    });
}

#[gpui::test]
fn add_button_and_chips_work_by_click_and_keyboard(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    vcx.simulate_keystrokes("enter");
    let issue = view.read_with(vcx, |t, _| t.detail.as_ref().unwrap().id);
    click("react-issue", vcx);
    assert!(picker(&view, vcx).expect("button opens it").focused);
    vcx.simulate_keystrokes("enter");
    assert_eq!(mine(&fx), vec![(None, "👍".to_string())]);
    let chip = format!("reaction-{issue}-👍");
    click(&chip, vcx);
    assert!(mine(&fx).is_empty(), "clicking my chip takes it back");
    vcx.simulate_keystrokes("cmd-z");
    assert_eq!(mine(&fx).len(), 1, "focus survived the chip that vanished");
    // Someone else's chip stays when mine leaves, and keeps the focus a click (or Tab) gave it:
    // Enter and Space toggle it, and the list bindings for those keys do not run.
    view.update(vcx, |t, cx| {
        let other = Uuid::from_u128(77);
        let row = Reaction {
            id: reaction_id(other, issue, None, "🎉"),
            team_id: Uuid::from_u128(2),
            issue_id: issue,
            comment_id: None,
            user_id: other,
            emoji: "🎉".into(),
            created_at: 1,
        };
        let insert = protocol::Op::Insert {
            model: ModelKind::Reaction,
            id: row.id,
            fields: row.to_fields(),
        };
        t.mutate(vec![insert], cx);
    });
    let party = (None, "🎉".to_string());
    click(&format!("reaction-{issue}-🎉"), vcx);
    assert!(mine(&fx).contains(&party), "click joins them");
    vcx.simulate_keystrokes("enter");
    assert!(
        !mine(&fx).contains(&party),
        "Enter toggled the focused chip"
    );
    vcx.simulate_keystrokes("space");
    assert!(mine(&fx).contains(&party), "Space too");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.detail.as_ref().map(|d| d.id), Some(issue));
        assert!(t.fx.menu.is_none() && t.overlay == Overlay::None);
    });
}

#[gpui::test]
fn comment_reactions_leave_with_the_comment_and_return_on_undo(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    vcx.simulate_keystrokes("enter");
    let comment = view.update(vcx, |t, cx| {
        let issue = t.detail.as_ref().unwrap().id;
        let body = model::richtext::from_plain("nice");
        let id = t.add_comment_body(issue, body, None, cx).unwrap();
        t.toggle_reaction(issue, Some(id), "👀", cx);
        id
    });
    // react to the comment through its own button
    click(&format!("react-row-{comment}"), vcx);
    vcx.simulate_input("tada");
    vcx.simulate_keystrokes("enter");
    let both = mine(&fx);
    assert_eq!(both.len(), 2, "{both:?}");
    assert!(both.iter().all(|(c, _)| *c == Some(comment)));
    view.update(vcx, |t, cx| t.delete_comment(comment, cx));
    vcx.run_until_parked();
    assert!(mine(&fx).is_empty());
    // (Deleted from the test, not from its button: put the focus where the button leaves it.)
    vcx.update(|window, cx| {
        let page = view.read(cx).focus.clone();
        window.focus(&page, cx);
    });
    vcx.simulate_keystrokes("cmd-z");
    assert_eq!(mine(&fx), both, "one undo restores comment and reactions");
    // a picker on a comment that disappears closes by itself
    click(&format!("react-row-{comment}"), vcx);
    assert!(picker(&view, vcx).is_some());
    view.update(vcx, |t, cx| t.delete_comment(comment, cx));
    vcx.run_until_parked();
    assert!(picker(&view, vcx).is_none());
    vcx.simulate_keystrokes("s");
    view.read_with(vcx, |t, _| assert!(t.overlay == Overlay::Picker));
}

#[gpui::test]
fn the_inbox_preview_reacts_on_the_issue_and_its_comments(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let issue = fx.issues[1];
    let notif = Uuid::from_u128(900);
    let comment = view.update_in(vcx, |t, window, cx| {
        let body = model::richtext::from_plain("nice");
        let comment = t.add_comment_body(issue, body, None, cx).unwrap();
        let row = Notification {
            id: notif,
            user_id: t.me,
            kind: crate::services::notify::KIND_COMMENT,
            issue_id: Some(issue),
            actor_id: t.me,
            read_at: None,
            created_at: sync_client::runtime::now_ms(),
        };
        let insert = protocol::Op::Insert {
            model: ModelKind::Notification,
            id: notif,
            fields: row.to_fields(),
        };
        t.mutate(vec![insert], cx);
        t.set_view(View::Inbox, window, cx);
        t.select_notification(notif, cx);
        comment
    });
    vcx.run_until_parked();
    // the description's add button, and Shift-R, open the same picker on the previewed issue
    click("react-issue", vcx);
    vcx.simulate_keystrokes("enter");
    assert_eq!(mine(&fx), vec![(None, "👍".to_string())]);
    click(&format!("reaction-{issue}-👍"), vcx);
    assert!(mine(&fx).is_empty(), "the chip takes it back");
    vcx.simulate_keystrokes("shift-r");
    vcx.simulate_input("rocket");
    vcx.simulate_keystrokes("enter");
    assert_eq!(mine(&fx), vec![(None, "🚀".to_string())]);
    // a comment, from its header button, then its chip
    click(&format!("react-{comment}"), vcx);
    vcx.simulate_keystrokes("enter");
    assert!(mine(&fx).iter().any(|(c, _)| *c == Some(comment)));
    let chip = mine(&fx)
        .into_iter()
        .find(|(c, _)| *c == Some(comment))
        .unwrap()
        .1;
    click(&format!("reaction-{comment}-{chip}"), vcx);
    assert_eq!(mine(&fx).len(), 1);
    view.read_with(vcx, |t, _| {
        assert!(
            t.view == View::Inbox && t.detail.is_none(),
            "stays in the inbox"
        )
    });
    // leaving the inbox closes an open picker
    click("react-issue", vcx);
    view.update_in(vcx, |t, window, cx| t.set_view(View::MyIssues, window, cx));
    vcx.run_until_parked();
    view.read_with(vcx, |t, _| assert!(t.inbox_ui.reaction_picker.is_none()));
}
