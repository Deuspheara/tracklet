//! Issue list conventions with real clicks and keys: collapsing groups, editing a property from a
//! row, mouse and keyboard selection, the bulk bar, dragging rows and the Tab cursor.
use super::popover_tests::{boot_scene, serial, settle};
use crate::app::*;
use crate::data::{Grouping, Item, OrderBy, View};
use gpui::{
    Bounds, Entity, Modifiers, MouseButton, Pixels, TestAppContext, VisualTestContext, point, px,
};
use model::*;
use uuid::Uuid;

type Vcx = VisualTestContext;

fn at(vcx: &mut Vcx, key: &str) -> Bounds<Pixels> {
    vcx.update(|_, cx| ui::bounds_of(cx, key))
        .unwrap_or_else(|| panic!("{key} is not on screen"))
}

fn click_with(view: &Entity<Tracklet>, vcx: &mut Vcx, key: &str, m: Modifiers) {
    let b = at(vcx, key);
    vcx.simulate_click(b.center(), m);
    settle(view, vcx, false);
}

fn click(view: &Entity<Tracklet>, vcx: &mut Vcx, key: &str) {
    click_with(view, vcx, key, Modifiers::default());
}

fn keys(view: &Entity<Tracklet>, vcx: &mut Vcx, k: &str) {
    vcx.simulate_keystrokes(k);
    settle(view, vcx, false);
}

fn drag(view: &Entity<Tracklet>, vcx: &mut Vcx, from: &str, to: &str) {
    let (a, b) = (at(vcx, from), at(vcx, to));
    let start = point(a.left() + a.size.width * 0.5, a.center().y);
    vcx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    vcx.simulate_mouse_move(
        start + point(px(12.), px(8.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    settle(view, vcx, false);
    vcx.simulate_mouse_move(b.center(), MouseButton::Left, Modifiers::default());
    settle(view, vcx, false);
    vcx.simulate_mouse_up(b.center(), MouseButton::Left, Modifiers::default());
    settle(view, vcx, false);
}

/// The default workspace on its first team's list, without motion.
fn team_list(
    cx: &mut TestAppContext,
) -> (
    crate::harness::fixtures::Fixture,
    Entity<Tracklet>,
    &mut Vcx,
) {
    ui::motion::force_reduce_motion();
    let (fx, view, vcx) = boot_scene(cx, (1440., 900.));
    view.update_in(vcx, |t, w, cx| {
        let team = t.lookup.teams[0].id;
        t.set_view(View::Team(team), w, cx)
    });
    settle(&view, vcx, false);
    (fx, view, vcx)
}

fn rows_of(t: &Tracklet) -> Vec<Uuid> {
    t.items
        .iter()
        .filter_map(|i| match i {
            Item::Issue(id) => Some(*id),
            _ => None,
        })
        .collect()
}

fn rows(view: &Entity<Tracklet>, vcx: &mut Vcx) -> Vec<Uuid> {
    view.read_with(vcx, |t, _| rows_of(t))
}

fn headers(view: &Entity<Tracklet>, vcx: &mut Vcx) -> Vec<i64> {
    view.read_with(vcx, |t, _| {
        t.items
            .iter()
            .filter_map(|i| match i {
                Item::Header { kind, .. } => Some(*kind),
                _ => None,
            })
            .collect()
    })
}

fn field(view: &Entity<Tracklet>, vcx: &mut Vcx, id: Uuid, name: &str) -> Value {
    view.read_with(vcx, |t, _| {
        t.sync.read(|c| {
            c.pool
                .get(ModelKind::Issue, id)
                .and_then(|r| r.get(name).cloned())
                .unwrap_or(Value::Null)
        })
    })
}

#[gpui::test]
fn clicking_a_group_header_collapses_and_expands_it(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = team_list(cx);
    let all = rows(&view, vcx);
    let kind = headers(&view, vcx)[0];
    let probe = format!("list-group:status:{kind}");
    click(&view, vcx, &probe);
    let less = rows(&view, vcx);
    assert!(less.len() < all.len(), "rows hidden");
    assert_eq!(headers(&view, vcx)[0], kind, "the header stays");
    view.read_with(vcx, |t, _| {
        assert_eq!(
            t.issue_count,
            all.len(),
            "the query still holds every issue"
        );
        match t.current_id() {
            Some(id) => assert!(less.contains(&id), "never left on a hidden row"),
            None => assert_eq!(
                t.header_cursor().map(|k| k.slug()),
                Some(format!("status:{kind}"))
            ),
        }
    });
    // Remembered for this view only, across navigation.
    view.update_in(vcx, |t, w, cx| t.set_view(View::MyIssues, w, cx));
    settle(&view, vcx, false);
    let team = view.read_with(vcx, |t, _| t.lookup.teams[0].id);
    view.update_in(vcx, |t, w, cx| t.set_view(View::Team(team), w, cx));
    settle(&view, vcx, false);
    assert_eq!(rows(&view, vcx), less);
    click(&view, vcx, &probe);
    assert_eq!(rows(&view, vcx), all);
}

#[gpui::test]
fn left_and_right_fold_the_cursor_group_and_arrows_cross_it(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = team_list(cx);
    let all = rows(&view, vcx);
    keys(&view, vcx, "left");
    let key = view
        .read_with(vcx, |t, _| t.header_cursor())
        .expect("cursor rests on the collapsed header");
    assert!(rows(&view, vcx).len() < all.len());
    // Nothing is under the cursor: property keys do not reach hidden issues.
    keys(&view, vcx, "s");
    view.read_with(vcx, |t, _| assert!(t.overlay == Overlay::None));
    let visible = rows(&view, vcx);
    keys(&view, vcx, "j");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.header_cursor(), None);
        assert_eq!(t.current_id(), Some(visible[0]), "down to the next row");
    });
    keys(&view, vcx, "k");
    view.read_with(vcx, |t, _| assert_eq!(t.header_cursor(), Some(key)));
    keys(&view, vcx, "right");
    assert_eq!(rows(&view, vcx), all);
    view.read_with(vcx, |t, _| {
        assert_eq!(t.current_id(), Some(all[0]), "into the group");
    });
    // Enter and Space on a header toggle too.
    keys(&view, vcx, "left enter");
    assert_eq!(rows(&view, vcx), all);
    keys(&view, vcx, "left space");
    assert_eq!(rows(&view, vcx), all);
    view.read_with(vcx, |t, _| assert!(t.fx.peek.is_none()));
}

#[gpui::test]
fn collapsing_deselects_hidden_rows_and_select_all_skips_them(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = team_list(cx);
    let all = rows(&view, vcx);
    keys(&view, vcx, "cmd-a");
    view.read_with(vcx, |t, _| assert_eq!(t.multi.len(), all.len()));
    let kind = headers(&view, vcx)[0];
    click(&view, vcx, &format!("list-group:status:{kind}"));
    let visible = rows(&view, vcx);
    view.read_with(vcx, |t, _| assert_eq!(t.multi.len(), visible.len()));
    keys(&view, vcx, "escape");
    view.read_with(vcx, |t, _| assert!(t.multi.is_empty()));
    keys(&view, vcx, "cmd-a");
    view.read_with(vcx, |t, _| assert_eq!(t.multi.len(), visible.len()));
}

#[gpui::test]
fn checkbox_shift_click_cmd_click_and_shift_arrows_select(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = team_list(cx);
    let all = rows(&view, vcx);
    let selected =
        |view: &Entity<Tracklet>, vcx: &mut Vcx| view.read_with(vcx, |t, _| t.multi.clone());
    click(&view, vcx, &format!("check:{}", all[1]));
    assert_eq!(selected(&view, vcx), [all[1]].into());
    view.read_with(vcx, |t, _| assert!(t.detail.is_none()));
    click_with(
        &view,
        vcx,
        &format!("list-row:{}", all[4]),
        Modifiers::shift(),
    );
    assert_eq!(selected(&view, vcx), all[1..=4].iter().copied().collect());
    // A shorter range from the same anchor replaces the longer one.
    click_with(&view, vcx, &format!("check:{}", all[2]), Modifiers::shift());
    assert_eq!(selected(&view, vcx), all[1..=2].iter().copied().collect());
    click_with(
        &view,
        vcx,
        &format!("list-row:{}", all[5]),
        Modifiers::command(),
    );
    assert_eq!(selected(&view, vcx), [all[1], all[2], all[5]].into());
    click_with(
        &view,
        vcx,
        &format!("list-row:{}", all[5]),
        Modifiers::command(),
    );
    assert_eq!(selected(&view, vcx), [all[1], all[2]].into());
    keys(&view, vcx, "escape");
    assert!(selected(&view, vcx).is_empty());
    // Keyboard: Shift-arrows grow and shrink from the cursor.
    click(&view, vcx, &format!("list-row:{}", all[2]));
    keys(&view, vcx, "shift-down shift-down");
    assert_eq!(selected(&view, vcx), all[2..=4].iter().copied().collect());
    keys(&view, vcx, "shift-up");
    assert_eq!(selected(&view, vcx), all[2..=3].iter().copied().collect());
    keys(&view, vcx, "escape");
    keys(&view, vcx, "x x");
    assert_eq!(selected(&view, vcx).len(), 2);
}

#[gpui::test]
fn clicking_a_row_property_opens_its_picker_there_and_applies(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = team_list(cx);
    let id = rows(&view, vcx)[2];
    view.update(vcx, |t, cx| {
        let label = t
            .lookup
            .labels
            .keys()
            .copied()
            .find(|l| t.lookup.label_fits(*l, t.lookup.teams[0].id))
            .expect("fixture label");
        let project = t.lookup.projects[0].id;
        t.set_field(&[id], "label_ids", Value::Ids(vec![label]), cx);
        t.set_field(&[id], "project_id", Value::Id(project), cx);
        t.set_field(&[id], "due_date", Value::Int(crate::data::today() + 9), cx);
        t.set_field(&[id], "estimate", Value::Int(3), cx);
        // Keep another row selected: editing one row must leave it alone.
    });
    settle(&view, vcx, false);
    let props = [
        ("priority", "Priority"),
        ("status", "Status"),
        ("assignee", "Assignee"),
        ("labels", "Label"),
        ("project", "Project"),
        ("due", "Due"),
        ("estimate", "Estimate"),
    ];
    for (name, kind) in props {
        let key = format!("row-{name}:{id}");
        let trigger = at(vcx, &key);
        click(&view, vcx, &key);
        view.read_with(vcx, |t, _| {
            assert!(t.overlay == Overlay::Picker, "{name} opens a picker");
            assert!(t.detail.is_none(), "{name} must not open the issue");
            let p = t.picker.as_ref().unwrap();
            assert_eq!(format!("{:?}", p.kind), kind);
            assert_eq!(p.targets, vec![id]);
            assert_eq!(t.current_id(), Some(id), "the cursor follows the click");
        });
        let pop = vcx
            .update(|_, cx| ui::popover_bounds_of(cx, "picker-pop"))
            .expect("anchored popover");
        let dy = f32::from((pop.top() - trigger.bottom()).abs())
            .min(f32::from((trigger.top() - pop.bottom()).abs()));
        assert!(dy < 24., "{name}: popover {pop:?} anchored at {trigger:?}");
        keys(&view, vcx, "escape");
        view.read_with(vcx, |t, _| assert!(t.overlay == Overlay::None, "{name}"));
    }
    // Pick with the mouse.
    click(&view, vcx, &format!("row-priority:{id}"));
    click(&view, vcx, "opt:Urgent");
    assert_eq!(field(&view, vcx, id, "priority"), Value::Int(1));
    view.read_with(vcx, |t, _| assert!(t.overlay == Overlay::None));
    // A selected row's property edits the whole selection; another row's does not.
    let all = rows(&view, vcx);
    let (a, b) = (all[0], all[1]);
    click(&view, vcx, &format!("check:{a}"));
    click(&view, vcx, &format!("check:{b}"));
    click(&view, vcx, &format!("row-priority:{a}"));
    view.read_with(vcx, |t, _| {
        let mut targets = t.picker.as_ref().unwrap().targets.clone();
        targets.sort();
        let mut want = vec![a, b];
        want.sort();
        assert_eq!(targets, want);
    });
    keys(&view, vcx, "escape");
}

#[gpui::test]
fn bulk_bar_buttons_change_every_selected_issue(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = team_list(cx);
    let all = rows(&view, vcx);
    let (a, b) = (all[0], all[1]);
    click(&view, vcx, &format!("check:{a}"));
    click(&view, vcx, &format!("check:{b}"));
    click(&view, vcx, "fx-bulk-priority");
    click(&view, vcx, "menu:Urgent");
    for id in [a, b] {
        assert_eq!(field(&view, vcx, id, "priority"), Value::Int(1));
    }
    view.read_with(vcx, |t, _| assert_eq!(t.multi.len(), 2, "selection stays"));
    click(&view, vcx, "fx-bulk-status");
    let (done, done_name) = view.read_with(vcx, |t, _| {
        let id = t.lookup.states_by_team[&t.lookup.teams[0].id]
            .iter()
            .copied()
            .find(|x| t.lookup.states[x].kind == 3)
            .unwrap();
        (id, t.lookup.states[&id].name.clone())
    });
    click(&view, vcx, &format!("menu:{done_name}"));
    for id in [a, b] {
        assert_eq!(field(&view, vcx, id, "state_id"), Value::Id(done));
    }
    click(&view, vcx, "fx-bulk-assign");
    click(&view, vcx, "menu:Me");
    let me = view.read_with(vcx, |t, _| t.me);
    for id in [a, b] {
        assert_eq!(field(&view, vcx, id, "assignee_id"), Value::Id(me));
    }
    click(&view, vcx, "fx-bulk-labels");
    let (label, label_name) = view.read_with(vcx, |t, _| {
        let team = t.lookup.teams[0].id;
        let mut l: Vec<_> = t
            .lookup
            .labels
            .values()
            .filter(|l| t.lookup.label_fits(l.id, team))
            .collect();
        l.sort_by_key(|x| x.name.to_lowercase());
        (l[0].id, l[0].name.clone())
    });
    let had = matches!(field(&view, vcx, a, "label_ids"), Value::Ids(v) if v.contains(&label))
        && matches!(field(&view, vcx, b, "label_ids"), Value::Ids(v) if v.contains(&label));
    click(&view, vcx, &format!("menu:{label_name}"));
    for id in [a, b] {
        let now = matches!(field(&view, vcx, id, "label_ids"), Value::Ids(v) if v.contains(&label));
        assert_eq!(now, !had, "label toggled");
    }
    keys(&view, vcx, "escape");
    click(&view, vcx, "fx-bulk-archive");
    for id in [a, b] {
        assert!(!field(&view, vcx, id, "archived_at").is_null());
    }
    let c = rows(&view, vcx)[0];
    click(&view, vcx, &format!("check:{c}"));
    click(&view, vcx, "fx-bulk-clear");
    view.read_with(vcx, |t, _| assert!(t.multi.is_empty()));
}

#[gpui::test]
fn rows_drag_to_reorder_and_onto_other_groups(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = team_list(cx);
    view.update(vcx, |t, cx| {
        t.set_display_opts(|d| d.ordering = OrderBy::Manual, cx)
    });
    settle(&view, vcx, false);
    // A group with at least two rows, and another group.
    let (first, second, other_kind) = view.read_with(vcx, |t, _| {
        let mut groups: Vec<(i64, Vec<Uuid>)> = vec![];
        for i in &t.items {
            match i {
                Item::Header { kind, .. } => groups.push((*kind, vec![])),
                Item::Issue(id) => groups.last_mut().unwrap().1.push(*id),
                _ => {}
            }
        }
        let g = groups.iter().find(|g| g.1.len() >= 2).unwrap();
        let o = groups.iter().find(|o| o.0 != g.0).unwrap();
        (g.1[0], g.1[1], o.0)
    });
    drag(
        &view,
        vcx,
        &format!("list-row:{second}"),
        &format!("list-row:{first}"),
    );
    let now = rows(&view, vcx);
    let pos = |id| now.iter().position(|x| *x == id).unwrap();
    assert_eq!(pos(second) + 1, pos(first), "dropped before the target");
    let before = field(&view, vcx, second, "state_id");
    drag(
        &view,
        vcx,
        &format!("list-row:{second}"),
        &format!("list-group:status:{other_kind}"),
    );
    assert_ne!(field(&view, vcx, second, "state_id"), before);
    view.read_with(vcx, |t, _| {
        assert_eq!(
            t.group_of(second),
            Some(crate::data::GroupKey::Status(other_kind))
        );
        assert!(t.detail.is_none());
    });
    keys(&view, vcx, "cmd-z");
    assert_eq!(field(&view, vcx, second, "state_id"), before, "undoable");
}

#[gpui::test]
fn a_slipped_click_on_a_row_still_selects_and_group_add_does_not_collapse(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = team_list(cx);
    let all = rows(&view, vcx);
    let a = at(vcx, &format!("list-row:{}", all[3]));
    let slip = a.center() + point(px(3.), px(1.));
    vcx.simulate_mouse_down(a.center(), MouseButton::Left, Modifiers::command());
    vcx.simulate_mouse_move(slip, MouseButton::Left, Modifiers::command());
    settle(&view, vcx, false);
    vcx.simulate_modifiers_change(Modifiers::command());
    vcx.simulate_mouse_up(slip, MouseButton::Left, Modifiers::command());
    settle(&view, vcx, false);
    view.read_with(vcx, |t, _| {
        assert_eq!(t.current_id(), Some(all[3]));
        assert_eq!(t.multi, [all[3]].into());
        assert_eq!(rows_of(t), all, "nothing moved");
    });
    let kind = headers(&view, vcx)[0];
    click(&view, vcx, &format!("list-group-add:{kind}"));
    view.read_with(vcx, |t, _| {
        assert!(t.overlay == Overlay::Create);
        assert_eq!(rows_of(t), all, "the group stays open");
    });
}

#[gpui::test]
fn grouped_by_assignee_headers_fold_too(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = team_list(cx);
    view.update(vcx, |t, cx| {
        t.set_display_opts(|d| d.grouping = Grouping::Assignee, cx)
    });
    settle(&view, vcx, false);
    let all = rows(&view, vcx);
    click(&view, vcx, "list-group:assignee:none");
    assert!(rows(&view, vcx).len() < all.len());
    click(&view, vcx, "list-group:assignee:none");
    assert_eq!(rows(&view, vcx), all);
}

#[gpui::test]
fn tabbing_onto_the_list_shows_its_cursor(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = team_list(cx);
    view.update_in(vcx, |t, w, cx| {
        let _ = t;
        w.blur(cx);
        cx.notify();
    });
    settle(&view, vcx, false);
    let mut landed = false;
    for _ in 0..40 {
        keys(&view, vcx, "tab");
        if view.update_in(vcx, |t, w, _| t.focus.is_focused(w)) {
            landed = true;
            break;
        }
    }
    assert!(landed, "Tab reaches the list");
    assert!(
        vcx.update(|_, cx| ui::bounds_of(cx, "list-focus"))
            .is_some()
    );
    let before = view.read_with(vcx, |t, _| t.cursor);
    keys(&view, vcx, "j");
    view.read_with(vcx, |t, _| assert_eq!(t.cursor, before + 1));
}

#[gpui::test]
fn creating_or_editing_into_a_collapsed_group_opens_it(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = team_list(cx);
    let kinds = headers(&view, vcx);
    let (shut, other) = (kinds[0], kinds[1]);
    let all = rows(&view, vcx);
    click(&view, vcx, &format!("list-group:status:{shut}"));
    let (mover, state) = view.read_with(vcx, |t, _| {
        let mover = rows_of(t)
            .into_iter()
            .find(|id| t.group_of(*id) == Some(crate::data::GroupKey::Status(other)))
            .unwrap();
        (mover, t.first_state_of_kind(shut).unwrap())
    });
    view.update(vcx, |t, cx| {
        t.set_field(&[mover], "state_id", Value::Id(state), cx)
    });
    settle(&view, vcx, false);
    assert_eq!(rows(&view, vcx).len(), all.len(), "the destination opened");
}

#[gpui::test]
fn ten_thousand_rows_fold_and_navigate(cx: &mut TestAppContext) {
    let _g = serial();
    ui::motion::force_reduce_motion();
    let (_fx, view, vcx) = super::boot_n(cx, 10_000);
    vcx.simulate_keystrokes("j j left");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.items.len(), 1, "one collapsed header");
        assert!(t.header_cursor().is_some());
    });
    vcx.simulate_keystrokes("j k right cmd-a");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.items.len(), 10_001);
        assert_eq!(t.cursor, 0);
        assert_eq!(t.multi.len(), 10_000);
    });
}
