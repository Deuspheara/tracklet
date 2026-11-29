//! Filter groups and the filters that look beyond an issue's own row, on a real list.
//!
//! Depends on: `tests` (offline fixture of three Todo issues).
use super::{Fixture, boot};
use crate::app::RelKind;
use crate::data::*;
use crate::screens::filters::{Menu, MenuKind, Sub};
use gpui::{TestAppContext, VisualTestContext};
use model::*;
use uuid::Uuid;

type App = gpui::Entity<crate::app::Tracklet>;

fn shown(view: &App, vcx: &mut VisualTestContext) -> Vec<Uuid> {
    let mut ids = view.read_with(vcx, |t, _| t.query.ids().to_vec());
    ids.sort();
    ids
}

fn filter(view: &App, vcx: &mut VisualTestContext, f: Filter) {
    view.update(vcx, |t, cx| t.apply_filter(|held, _| *held = f, cx));
}

fn clause(field: FilterField, v: Val) -> Clause {
    Clause::new(field, vec![v])
}

fn text(v: &str) -> Val {
    Val::Text(v.into())
}

fn setup(fx: &Fixture, view: &App, vcx: &mut VisualTestContext) -> [Uuid; 3] {
    let [a, b, c] = fx.issues[..] else {
        panic!("three issues")
    };
    view.update(vcx, |t, cx| {
        t.set_field(&[a], "priority", Value::Int(1), cx);
        t.set_field(&[b], "estimate", Value::Int(3), cx);
        t.add_relation(a, b, RelKind::Blocks, cx);
    });
    [a, b, c]
}

#[gpui::test]
fn groups_combine_conditions_with_or_inside_and(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let [a, b, _] = setup(&fx, &view, vcx);
    let urgent = clause(FilterField::Priority, Val::Int(1));
    let sized = clause(FilterField::Estimate, Val::Int(3));
    let blocking = clause(FilterField::Relation, text("blocking"));
    let either = Filter {
        any: true,
        clauses: vec![urgent, sized],
        ..Default::default()
    };
    filter(
        &view,
        vcx,
        Filter {
            groups: vec![either.clone()],
            ..Default::default()
        },
    );
    assert_eq!(shown(&view, vcx), [a, b]);
    let both = Filter {
        clauses: vec![blocking],
        groups: vec![either],
        ..Default::default()
    };
    filter(&view, vcx, both.clone());
    assert_eq!(shown(&view, vcx), [a]);
    // Saved with a view and read back.
    assert_eq!(Filter::from_json(&both.to_json()), both);
    let said = view.read_with(vcx, |t, _| both.describe(&t.lookup).join("; "));
    assert!(said.contains(" or "), "{said}");
}

#[gpui::test]
fn chips_inside_groups_are_edited_and_emptied_groups_go(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let [_, b, _] = setup(&fx, &view, vcx);
    // Build "(estimate 3)" through the menu: add a group, then pick a value.
    view.update_in(vcx, |t, window, cx| {
        t.open_menu(Menu::new(MenuKind::Filter), window, cx);
        t.fx.group_target = Some(vec![0]);
        t.open_submenu(Sub::Field(FilterField::Estimate), true, cx);
    });
    vcx.run_until_parked();
    vcx.simulate_input("3");
    vcx.simulate_keystrokes("enter escape escape");
    vcx.run_until_parked();
    view.read_with(vcx, |t, _| {
        assert_eq!(t.filter.groups.len(), 1, "{:?}", t.filter);
        assert!(t.filter.groups[0].any);
        assert_eq!(t.chip_clauses().len(), 1);
    });
    assert_eq!(shown(&view, vcx), [b]);
    // Removing the only chip of the group removes the group.
    view.update(vcx, |t, cx| {
        t.edit_chip(
            0,
            |list, at| {
                list.remove(at);
            },
            cx,
        )
    });
    view.read_with(vcx, |t, _| assert!(t.filter.is_empty(), "{:?}", t.filter));
    assert_eq!(shown(&view, vcx).len(), 3);
}

#[gpui::test]
fn relation_link_subscriber_and_date_filters_follow_the_rows(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let [a, b, c] = setup(&fx, &view, vcx);
    let only = |field, v| Filter {
        clauses: vec![clause(field, v)],
        ..Default::default()
    };
    filter(&view, vcx, only(FilterField::Relation, text("blocked")));
    assert_eq!(shown(&view, vcx), [b]);
    filter(&view, vcx, only(FilterField::Relation, text("none")));
    assert_eq!(shown(&view, vcx), [c]);
    filter(&view, vcx, only(FilterField::Links, text("file")));
    assert!(shown(&view, vcx).is_empty());
    // A file arriving makes its issue match without touching the filter.
    let file = Uuid::from_u128(9100);
    let mut f = Fields::new();
    f.insert("id".into(), Value::Id(file));
    f.insert("issue_id".into(), Value::Id(c));
    fx.sync
        .with_core(|core| core.pool.set(Row::new(ModelKind::Attachment, file, f)));
    view.update(vcx, |t, cx| t.on_data(cx));
    assert_eq!(shown(&view, vcx), [c]);
    // The fixture's issues were made in 1970 by me.
    filter(&view, vcx, only(FilterField::Subscriber, Val::Me));
    assert_eq!(shown(&view, vcx), [a, b, c]);
    filter(&view, vcx, only(FilterField::Created, text("1w")));
    assert!(shown(&view, vcx).is_empty());
    let mut before = only(FilterField::Created, text("2001-01-01"));
    before.clauses[0].op = crate::data::Op::IsNot;
    filter(&view, vcx, before);
    assert_eq!(shown(&view, vcx), [a, b, c]);
    let mut finished = only(FilterField::Completed, text("2001-01-01"));
    finished.clauses[0].op = crate::data::Op::IsNot;
    filter(&view, vcx, finished);
    assert!(shown(&view, vcx).is_empty(), "nothing is finished");
}

#[test]
fn typed_dates_are_strict() {
    assert_eq!(parse_iso_day("1970-01-02"), Some(1));
    assert_eq!(parse_iso_day("2024-02-29"), Some(19_782));
    for bad in ["2025-02-29", "2024-2-9", "2024-13-01", "tomorrow", ""] {
        assert_eq!(parse_iso_day(bad), None, "{bad}");
    }
}
