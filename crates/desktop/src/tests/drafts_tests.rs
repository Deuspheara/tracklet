//! Saved drafts: closing the composer asks, a draft is taken up again, and creating the issue
//! removes it.
//!
//! Depends on: `popover_tests` (scene boot).
use super::popover_tests::{boot_scene, serial, settle};
use crate::app::*;
use crate::data::View;
use gpui::{Entity, TestAppContext, VisualTestContext};

type Vcx = VisualTestContext;

fn press(view: &Entity<Tracklet>, vcx: &mut Vcx, keys: &str) {
    for k in keys.split(' ') {
        vcx.simulate_keystrokes(k);
        settle(view, vcx, false);
    }
}

fn typed(view: &Entity<Tracklet>, vcx: &mut Vcx, text: &str) {
    vcx.simulate_input(text);
    settle(view, vcx, false);
}

fn open(view: &Entity<Tracklet>, vcx: &mut Vcx) {
    view.update_in(vcx, |t, w, cx| t.open_create(None, w, cx));
    settle(view, vcx, true);
}

#[gpui::test]
fn closing_with_text_asks_and_a_saved_draft_comes_back(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    // Nothing written: closing just closes.
    open(&view, vcx);
    press(&view, vcx, "escape");
    view.read_with(vcx, |t, _| assert!(t.overlay == Overlay::None));

    open(&view, vcx);
    typed(&view, vcx, "Tidy the logs");
    press(&view, vcx, "escape");
    view.read_with(vcx, |t, _| {
        assert!(t.create.as_ref().is_some_and(|c| c.confirm_close), "asks");
    });
    press(&view, vcx, "escape");
    view.read_with(vcx, |t, _| {
        let c = t.create.as_ref().expect("still writing");
        assert!(!c.confirm_close);
    });
    view.update_in(vcx, |t, w, cx| {
        if let Some(c) = &mut t.create {
            c.priority = 2;
        }
        t.save_draft(w, cx);
    });
    settle(&view, vcx, false);
    let id = view.read_with(vcx, |t, _| {
        assert!(t.overlay == Overlay::None);
        let drafts = t.drafts();
        assert_eq!(drafts.len(), 1);
        assert_eq!(drafts[0].1.title, "Tidy the logs");
        drafts[0].0
    });

    // Opened again it holds what was written, and closing unchanged does not ask.
    view.update_in(vcx, |t, w, cx| {
        t.set_view(View::Drafts, w, cx);
        t.open_draft(id, w, cx);
    });
    settle(&view, vcx, true);
    view.read_with(vcx, |t, cx| {
        let c = t.create.as_ref().expect("open");
        assert_eq!(c.title.read(cx).text(), "Tidy the logs");
        assert_eq!(c.priority, 2);
    });
    press(&view, vcx, "escape");
    view.read_with(vcx, |t, _| assert!(t.overlay == Overlay::None));

    // Creating the issue takes the draft away.
    view.update_in(vcx, |t, w, cx| {
        t.open_draft(id, w, cx);
        t.submit_create("Tidy the logs".into(), w, cx);
    });
    settle(&view, vcx, false);
    view.read_with(vcx, |t, _| assert!(t.drafts().is_empty()));
}

#[gpui::test]
fn discarding_keeps_nothing(cx: &mut TestAppContext) {
    let _g = serial();
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    open(&view, vcx);
    typed(&view, vcx, "Never mind");
    view.update_in(vcx, |t, w, cx| {
        t.request_close_create(w, cx);
        t.discard_composer(w, cx);
    });
    settle(&view, vcx, false);
    view.read_with(vcx, |t, _| {
        assert!(t.overlay == Overlay::None && t.drafts().is_empty());
    });
}
