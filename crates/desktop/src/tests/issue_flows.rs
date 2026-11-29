//! Issue feature flows on `TestAppContext`: due date and estimate pickers from the keyboard, relations,
//! sub-issues, duplicate, delete, move to team, comments, subscribe, each with undo.
use super::*;
use crate::app::{PickerKind, RelKind};
use crate::data::today;

fn field(fx: &Fixture, id: Uuid, name: &str) -> Option<Value> {
    fx.sync.read(|c| {
        c.pool
            .get(ModelKind::Issue, id)
            .and_then(|r| r.get(name).cloned())
    })
}

fn due(fx: &Fixture, id: Uuid) -> Option<i64> {
    field(fx, id, "due_date").and_then(|v| v.as_int())
}

fn issue_count(fx: &Fixture) -> usize {
    fx.sync.read(|c| c.pool.all(ModelKind::Issue).count())
}

#[gpui::test]
fn due_date_picker_types_a_date_and_undoes(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let first = fx.issues[0];
    vcx.simulate_keystrokes("d");
    view.read_with(vcx, |t, _| {
        assert!(t.overlay == Overlay::Picker);
        assert!(matches!(
            t.picker.as_ref().map(|p| &p.kind),
            Some(PickerKind::Due)
        ));
    });
    vcx.simulate_input("tomorrow");
    vcx.simulate_keystrokes("enter");
    assert_eq!(due(&fx, first), Some(today() + 1));
    view.read_with(vcx, |t, _| assert!(t.overlay == Overlay::None));
    vcx.simulate_keystrokes("cmd-z");
    assert_eq!(due(&fx, first), None, "undo clears the date");
}

#[gpui::test]
fn due_date_picker_moves_a_cursor_over_the_month_grid(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let first = fx.issues[0];
    vcx.simulate_keystrokes("d");
    vcx.simulate_keystrokes("right down");
    view.read_with(vcx, |t, _| {
        let cur = t
            .picker
            .as_ref()
            .and_then(|p| p.date.as_ref())
            .map(|d| d.cursor);
        assert_eq!(cur, Some(today() + 8), "right = +1 day, down = +1 week");
    });
    vcx.simulate_keystrokes("enter");
    assert_eq!(due(&fx, first), Some(today() + 8));
}

#[gpui::test]
fn estimate_picker_sets_points(cx: &mut TestAppContext) {
    let (fx, _view, vcx) = boot(cx);
    let first = fx.issues[0];
    vcx.simulate_keystrokes("shift-e");
    vcx.simulate_input("8");
    vcx.simulate_keystrokes("enter");
    assert_eq!(
        field(&fx, first, "estimate").and_then(|v| v.as_int()),
        Some(8)
    );
    vcx.simulate_keystrokes("cmd-z");
    assert!(field(&fx, first, "estimate").is_none_or(|v| v.is_null()));
}

#[gpui::test]
fn relations_add_show_reversed_and_remove_with_undo(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let (a, b) = (fx.issues[0], fx.issues[1]);
    let id = view
        .update(vcx, |t, cx| t.add_relation(a, b, RelKind::Blocks, cx))
        .expect("added");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.relations_of(a), vec![(id, RelKind::Blocks, b)]);
        assert_eq!(
            t.relations_of(b),
            vec![(id, RelKind::BlockedBy, a)],
            "reverse display"
        );
        assert!(
            t.blocked_issue_ids().contains(&b),
            "b shows the blocked badge"
        );
        assert!(!t.blocked_issue_ids().contains(&a));
    });
    // The mirrored statement is a contradiction and is refused.
    let again = view.update(vcx, |t, cx| t.add_relation(b, a, RelKind::Blocks, cx));
    assert!(again.is_none());
    view.update(vcx, |t, cx| t.remove_relation(id, cx));
    view.read_with(vcx, |t, _| assert!(t.relations_of(a).is_empty()));
    vcx.simulate_keystrokes("cmd-z");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.relations_of(a).len(), 1, "undo restores it")
    });
}

#[gpui::test]
fn marking_a_duplicate_closes_it_links_the_original_and_undoes_as_one(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let (dup, original) = (fx.issues[0], fx.issues[1]);
    let before = field(&fx, dup, "state_id");
    view.update(vcx, |t, cx| {
        t.add_relation(dup, original, RelKind::Duplicate, cx)
    });
    assert_eq!(field(&fx, dup, "state_id"), Some(Value::Id(fx.states[4])));
    assert_eq!(
        field(&fx, original, "state_id"),
        before,
        "only the duplicate"
    );
    view.update_in(vcx, |t, window, cx| t.open_detail(dup, window, cx));
    vcx.run_until_parked();
    let link =
        vcx.update(|window, _| ui::a11y::named(window, "Duplicate of ENG-2 Issue 1").bounds());
    vcx.simulate_click(link.center(), gpui::Modifiers::default());
    vcx.run_until_parked();
    view.read_with(vcx, |t, _| {
        assert_eq!(t.detail.as_ref().map(|d| d.id), Some(original))
    });
    view.update(vcx, |t, cx| t.undo(cx));
    assert_eq!(field(&fx, dup, "state_id"), before);
    view.read_with(vcx, |t, _| assert!(t.relations_of(dup).is_empty()));
}

#[gpui::test]
fn blocked_badge_clears_when_the_blocker_is_done(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let (a, b) = (fx.issues[0], fx.issues[1]);
    view.update(vcx, |t, cx| t.add_relation(a, b, RelKind::Blocks, cx));
    let done = fx.states[3];
    view.update(vcx, |t, cx| {
        t.set_field(&[a], "state_id", Value::Id(done), cx)
    });
    view.read_with(vcx, |t, _| assert!(t.blocked_issue_ids().is_empty()));
}

#[gpui::test]
fn sub_issues_create_reorder_promote_and_refuse_loops(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let p = fx.issues[0];
    let c1 = view
        .update(vcx, |t, cx| t.create_sub_issue(p, "First child", cx))
        .unwrap();
    let c2 = view
        .update(vcx, |t, cx| t.create_sub_issue(p, "Second child", cx))
        .unwrap();
    let key = |id| {
        fx.sync.read(|c| {
            c.pool
                .get(ModelKind::Issue, id)
                .map(|r| r.str("sort_key").to_string())
                .unwrap()
        })
    };
    assert!(key(c1) < key(c2), "appended after the siblings");
    assert_eq!(field(&fx, c1, "parent_id").and_then(|v| v.as_id()), Some(p));
    // Drag the second child above the first.
    view.update(vcx, |t, cx| t.reorder_sub_issue(c2, Some(c1), cx));
    assert!(key(c2) < key(c1));
    // A loop is refused.
    view.update(vcx, |t, cx| t.set_parent(&[p], Some(c1), cx));
    assert!(field(&fx, p, "parent_id").is_none_or(|v| v.is_null()));
    // Convert another issue to a sub-issue by dropping it on the list, then promote it back.
    let other = fx.issues[2];
    view.update(vcx, |t, cx| t.drop_on_sub_issue(p, other, None, cx));
    assert_eq!(
        field(&fx, other, "parent_id").and_then(|v| v.as_id()),
        Some(p)
    );
    view.update(vcx, |t, cx| t.set_parent(&[other], None, cx));
    assert!(field(&fx, other, "parent_id").is_none_or(|v| v.is_null()));
    vcx.simulate_keystrokes("cmd-z");
    assert_eq!(
        field(&fx, other, "parent_id").and_then(|v| v.as_id()),
        Some(p),
        "undo of the promotion"
    );
}

#[gpui::test]
fn inline_sub_issue_composer_stays_open_between_enters(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let p = fx.issues[0];
    vcx.update(|window, cx| view.update(cx, |t, cx| t.open_detail(p, window, cx)));
    vcx.update(|window, cx| view.update(cx, |t, cx| t.open_sub_composer(window, cx)));
    vcx.run_until_parked();
    let input = view.read_with(vcx, |t, _| t.detail.as_ref().unwrap().sub_input.clone());
    vcx.update(|window, cx| crate::app::focus_input(&input, window, cx));
    // (Typing letters via `simulate_input` would hit the list's single-key bindings: the real
    // platform prefers character input there, the test harness does not.)
    vcx.update(|_, cx| input.update(cx, |i, cx| i.set_text("Write tests", cx)));

    vcx.simulate_keystrokes("enter");
    vcx.update(|_, cx| input.update(cx, |i, cx| i.set_text("Ship it", cx)));
    vcx.simulate_keystrokes("enter");
    let titles: Vec<String> = fx.sync.read(|c| {
        c.pool
            .by_index(ModelKind::Issue, "parent_id", p)
            .map(|r| r.str("title").to_string())
            .collect()
    });
    assert_eq!(titles.len(), 2, "{titles:?}");
    view.read_with(vcx, |t, _| {
        assert!(t.detail.as_ref().unwrap().sub_composing, "still open")
    });
    vcx.simulate_keystrokes("escape");
    view.read_with(vcx, |t, _| {
        assert!(!t.detail.as_ref().unwrap().sub_composing)
    });
}

#[gpui::test]
fn duplicate_copies_properties_and_undoes(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let first = fx.issues[0];
    view.update(vcx, |t, cx| {
        t.set_field(&[first], "priority", Value::Int(2), cx);
        t.set_estimate(&[first], Some(5), cx);
    });
    let copy = view
        .update(vcx, |t, cx| t.duplicate_issue(first, cx))
        .expect("duplicated");
    assert_eq!(issue_count(&fx), 4);
    let title = field(&fx, copy, "title").and_then(|v| v.as_str().map(String::from));
    assert_eq!(title.as_deref(), Some("Copy of Issue 0"));
    assert_eq!(
        field(&fx, copy, "priority").and_then(|v| v.as_int()),
        Some(2)
    );
    assert_eq!(
        field(&fx, copy, "estimate").and_then(|v| v.as_int()),
        Some(5)
    );
    assert_eq!(
        field(&fx, copy, "number").and_then(|v| v.as_int()),
        Some(0),
        "the server assigns a fresh number"
    );
    vcx.simulate_keystrokes("cmd-z");
    assert_eq!(issue_count(&fx), 3);
}

#[gpui::test]
fn deleting_hides_an_issue_keeps_everything_and_restores_it(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let (p, other) = (fx.issues[0], fx.issues[1]);
    let child = view
        .update(vcx, |t, cx| t.create_sub_issue(p, "Child", cx))
        .unwrap();
    view.update(vcx, |t, cx| t.add_relation(p, other, RelKind::Related, cx));
    let deleted = |fx: &Fixture| fx.sync.read(|c| crate::data::is_trashed(&c.pool, p));
    view.update(vcx, |t, cx| t.delete_issues(&[p], cx));
    assert!(deleted(&fx));
    assert!(field(&fx, p, "archived_at").is_some_and(|v| !v.is_null()));
    assert_eq!(
        field(&fx, child, "parent_id").and_then(|v| v.as_id()),
        Some(p),
        "nothing about its relatives changes"
    );
    view.read_with(vcx, |t, _| {
        assert!(t.relations_of(other).is_empty(), "hidden meanwhile");
        assert!(!t.query.ids().contains(&p));
    });
    vcx.simulate_keystrokes("cmd-z");
    assert!(!deleted(&fx), "one undo");
    view.read_with(vcx, |t, _| assert_eq!(t.relations_of(other).len(), 1));
    // Long after the undo is gone, the archive page restores it.
    view.update(vcx, |t, cx| t.delete_issues(&[p], cx));
    view.update(vcx, |t, cx| t.archive_issues(&[p], true, cx));
    assert!(!deleted(&fx));
    assert!(field(&fx, p, "archived_at").is_none_or(|v| v.is_null()));
    view.read_with(vcx, |t, _| assert!(t.query.ids().contains(&p)));
}

#[gpui::test]
fn archive_and_unarchive(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let first = fx.issues[0];
    view.update(vcx, |t, cx| t.archive_issues(&[first], false, cx));
    assert!(field(&fx, first, "archived_at").is_some_and(|v| !v.is_null()));
    view.update(vcx, |t, cx| t.archive_issues(&[first], true, cx));
    assert!(field(&fx, first, "archived_at").is_none_or(|v| v.is_null()));
}

#[gpui::test]
fn comment_threads_edit_and_delete_own_comments(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let issue = fx.issues[0];
    let body = |s: &str| richtext::from_plain(s);
    let root = view
        .update(vcx, |t, cx| {
            t.add_comment_body(issue, body("root"), None, cx)
        })
        .unwrap();
    let reply = view
        .update(vcx, |t, cx| {
            t.add_comment_body(issue, body("reply"), Some(root), cx)
        })
        .unwrap();
    let parent_of = |id| {
        fx.sync.read(|c| {
            c.pool
                .get(ModelKind::Comment, id)
                .and_then(|r| r.id_field("parent_id"))
        })
    };
    assert_eq!(parent_of(reply), Some(root));
    // Edit my comment.
    vcx.update(|window, cx| view.update(cx, |t, cx| t.open_detail(issue, window, cx)));
    vcx.update(|window, cx| view.update(cx, |t, cx| t.start_comment_edit(root, window, cx)));
    view.read_with(vcx, |t, _| {
        assert!(t.detail.as_ref().unwrap().editing.is_some())
    });
    let editor = view.read_with(vcx, |t, _| {
        t.detail.as_ref().unwrap().editing.clone().unwrap().1
    });
    vcx.update(|_, cx| editor.update(cx, |i, cx| i.set_text("root, edited", cx)));
    vcx.update(|window, cx| view.update(cx, |t, cx| t.save_comment_edit(window, cx)));
    let text = fx.sync.read(|c| {
        match c
            .pool
            .get(ModelKind::Comment, root)
            .and_then(|r| r.get("body").cloned())
        {
            Some(Value::Bytes(b)) => richtext::to_plain(&b),
            _ => String::new(),
        }
    });
    assert_eq!(text, "root, edited");
    // Delete the root: the reply moves to the top level; undo restores the thread.
    view.update(vcx, |t, cx| t.delete_comment(root, cx));
    assert_eq!(parent_of(reply), None);
    vcx.simulate_keystrokes("cmd-z");
    assert_eq!(parent_of(reply), Some(root));
}

#[gpui::test]
fn move_to_team_creates_the_copy_and_deletes_the_original(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let team2 = Uuid::from_u128(77);
    let st2 = Uuid::from_u128(78);
    let ops = vec![
        protocol::Op::Insert {
            model: ModelKind::Team,
            id: team2,
            fields: Team {
                id: team2,
                name: "Ops".into(),
                key: "OPS".into(),
                created_at: 0,
            }
            .to_fields(),
        },
        protocol::Op::Insert {
            model: ModelKind::WorkflowState,
            id: st2,
            fields: WorkflowState {
                id: st2,
                team_id: team2,
                name: "Todo".into(),
                kind: 1,
                position: "a".into(),
                color: ui::theme::DEFAULT_LABEL_HEX.into(),
            }
            .to_fields(),
        },
    ];
    fx.sync.with_core(|c| c.mutate(ops, 0)).unwrap();
    view.update(vcx, |t, _| {
        t.lookup = std::sync::Arc::new(t.sync.read(crate::data::Lookup::build))
    });
    let first = fx.issues[0];
    let moved = view
        .update(vcx, |t, cx| t.move_issue_to_team(first, team2, cx))
        .expect("moved");
    assert!(field(&fx, first, "title").is_none(), "original removed");
    assert_eq!(
        field(&fx, moved, "team_id").and_then(|v| v.as_id()),
        Some(team2)
    );
    assert_eq!(
        field(&fx, moved, "state_id").and_then(|v| v.as_id()),
        Some(st2),
        "same state kind"
    );
    vcx.simulate_keystrokes("cmd-z");
    assert!(field(&fx, first, "title").is_some() && field(&fx, moved, "title").is_none());
}

#[gpui::test]
fn subscribe_toggles_explicitly(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let id = fx.issues[1];
    let before = view.read_with(vcx, |t, _| t.is_subscribed(id));
    vcx.simulate_keystrokes("j shift-s");
    view.read_with(vcx, |t, _| assert_eq!(t.is_subscribed(id), !before));
    vcx.simulate_keystrokes("shift-s");
    view.read_with(vcx, |t, _| assert_eq!(t.is_subscribed(id), before));
}
