//! The two bars at the top of a page: the filter row is there only while filtering, a click on
//! their buttons leaves the keyboard with the page, and what a document offers is reached from
//! the location bar.
//!
//! Depends on: `popover_tests` (scene boot), `sidebar_click_tests` (click helpers).
use super::popover_tests::{boot_scene, serial, settle};
use super::sidebar_click_tests::{click, go, teams};
use crate::app::Tracklet;
use crate::data::View;
use gpui::{Entity, TestAppContext, VisualTestContext};

type Vcx = VisualTestContext;

const WIN: (f32, f32) = (1440., 900.);

fn filter_row(view: &Entity<Tracklet>, vcx: &mut Vcx) -> bool {
    view.update(vcx, |t, cx| t.render_filter_bar(cx).is_some())
}

#[gpui::test]
fn the_filter_row_is_there_only_while_filtering(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    let team = teams(&view, vcx)[0];
    go(&view, vcx, View::Team(team));
    assert!(!filter_row(&view, vcx));
    // The tabs own their preset: no chips, no row.
    click(&view, vcx, "tab-active");
    assert!(!filter_row(&view, vcx));
    view.update(vcx, |t, cx| {
        t.apply_filter(|f, _| f.text = "export".into(), cx)
    });
    settle(&view, vcx, false);
    assert!(filter_row(&view, vcx));
    view.update(vcx, |t, cx| t.clear_filters(cx));
    settle(&view, vcx, false);
    assert!(!filter_row(&view, vcx));
}

#[gpui::test]
fn a_click_on_a_bar_button_leaves_the_keyboard_with_the_list(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    let team = teams(&view, vcx)[0];
    go(&view, vcx, View::Team(team));
    click(&view, vcx, "team-views");
    go(&view, vcx, View::Team(team));
    click(&view, vcx, "insights-toggle");
    click(&view, vcx, "insights-toggle");
    view.update_in(vcx, |t, window, _| {
        assert!(
            t.focus.is_focused(window),
            "the list still has the keyboard"
        );
    });
    let before = view.read_with(vcx, |t, _| t.cursor);
    vcx.simulate_keystrokes("j");
    settle(&view, vcx, false);
    view.read_with(vcx, |t, _| assert_eq!(t.cursor, before + 1));
}

#[gpui::test]
fn a_document_is_followed_templated_and_archived_from_the_location_bar(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, WIN);
    go(&view, vcx, View::Documents(None));
    click(&view, vcx, "doc-new");
    let View::Document(id) = view.read_with(vcx, |t, _| t.view.clone()) else {
        panic!("the new document opens");
    };
    let following = view.read_with(vcx, |t, _| t.is_following(id));
    click(&view, vcx, "doc-follow");
    view.read_with(vcx, |t, _| assert_ne!(t.is_following(id), following));

    let template = |view: &Entity<Tracklet>, vcx: &mut Vcx| {
        view.read_with(vcx, |t, _| t.documents(|d| d.id == id)[0].template)
    };
    click(&view, vcx, "doc-more");
    click(&view, vcx, "doc-template-toggle");
    assert!(template(&view, vcx));
    view.read_with(vcx, |t, _| assert!(!t.doc.as_ref().expect("page").menu));

    // The list starts a copy from the template's row, without opening the template.
    go(&view, vcx, View::Documents(None));
    click(&view, vcx, "doc-from-template");
    let View::Document(copy) = view.read_with(vcx, |t, _| t.view.clone()) else {
        panic!("the copy opens");
    };
    assert_ne!(copy, id);

    go(&view, vcx, View::Document(id));
    click(&view, vcx, "doc-more");
    click(&view, vcx, "doc-archive");
    view.read_with(vcx, |t, _| {
        assert!(t.documents(|d| d.id == id).is_empty(), "archived");
    });
}
