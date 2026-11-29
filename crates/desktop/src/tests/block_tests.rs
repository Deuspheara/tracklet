//! Blocks written in a real editor: tables with their keys and column menu, collapsible
//! sections, inline images and diagrams, as the issue's document stores them.
//!
//! Depends on: `popover_tests` (scene boot).
use super::popover_tests::{boot_scene, serial, settle};
use crate::app::*;
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};
use model::richtext::{Block, RichLayout};
use ui::TextInput;
use uuid::Uuid;

type Vcx = VisualTestContext;

/// Open the first issue with an empty, focused description.
fn editor(cx: &mut TestAppContext) -> (Entity<Tracklet>, Entity<TextInput>, Uuid, &mut Vcx) {
    let (_fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let issue = view.update_in(vcx, |t, w, cx| {
        let id = *t.query.ids().first().expect("an issue");
        t.open_detail(id, w, cx);
        id
    });
    settle(&view, vcx, false);
    let input = view.read_with(vcx, |t, _| t.detail.as_ref().expect("open").desc.clone());
    view.update_in(vcx, |_, w, cx| crate::app::focus_input(&input, w, cx));
    settle(&view, vcx, false);
    vcx.simulate_keystrokes("cmd-a backspace");
    settle(&view, vcx, false);
    (view, input, issue, vcx)
}

fn typed(view: &Entity<Tracklet>, vcx: &mut Vcx, text: &str) {
    vcx.simulate_input(text);
    settle(view, vcx, false);
}

fn press(view: &Entity<Tracklet>, vcx: &mut Vcx, keys: &str) {
    for k in keys.split(' ') {
        vcx.simulate_keystrokes(k);
        settle(view, vcx, false);
    }
}

fn stored(view: &Entity<Tracklet>, vcx: &mut Vcx) -> RichLayout {
    view.read_with(vcx, |t, _| t.detail.as_ref().expect("open").rich.layout())
}

#[gpui::test]
fn a_table_is_filled_with_tab_and_reshaped_from_its_menu(cx: &mut TestAppContext) {
    let _g = serial();
    let (view, _, _, vcx) = editor(cx);
    typed(&view, vcx, "/table");
    press(&view, vcx, "enter");
    assert_eq!(stored(&view, vcx).text, "Column 1\tColumn 2\n\t");
    press(&view, vcx, "tab tab");
    typed(&view, vcx, "a");
    press(&view, vcx, "tab");
    typed(&view, vcx, "b");
    press(&view, vcx, "tab");
    typed(&view, vcx, "c");
    let l = stored(&view, vcx);
    assert_eq!(l.text, "Column 1\tColumn 2\na\tb\nc\t");
    assert_eq!(l.blocks, [Block::Table; 3]);
    // Backspace and Delete never join cells.
    press(&view, vcx, "tab backspace delete");
    assert_eq!(stored(&view, vcx).text, l.text);
    // Inside a table the menu offers what changes the table.
    press(&view, vcx, "shift-tab space");
    typed(&view, vcx, "/right");
    press(&view, vcx, "enter");
    assert_eq!(
        stored(&view, vcx).text,
        "Column 1\tColumn 2\t\na\tb \t\nc\t\t"
    );
    // The caret is in the new cell: delete its column again.
    typed(&view, vcx, "/del");
    press(&view, vcx, "down enter");
    assert_eq!(stored(&view, vcx).text, "Column 1\tColumn 2\na\tb \nc\t");
    // Enter adds a row; from an empty one it leaves the table.
    press(&view, vcx, "cmd-down enter enter");
    let l = stored(&view, vcx);
    assert_eq!(l.blocks.last(), Some(&Block::Paragraph), "{l:?}");
    assert_eq!(l.blocks.iter().filter(|b| **b == Block::Table).count(), 3);
}

#[gpui::test]
fn a_section_folds_and_the_caret_steps_over_it(cx: &mut TestAppContext) {
    let _g = serial();
    let (view, input, _, vcx) = editor(cx);
    typed(&view, vcx, ">>> Why");
    press(&view, vcx, "enter");
    typed(&view, vcx, "because");
    press(&view, vcx, "enter enter");
    typed(&view, vcx, "after");
    let l = stored(&view, vcx);
    assert_eq!(l.text, "Why\nbecause\nafter");
    assert_eq!(l.blocks, [Block::Toggle, Block::Detail, Block::Paragraph]);
    // Fold it from the chevron left of the summary.
    press(&view, vcx, "cmd-up");
    settle(&view, vcx, true);
    let caret = input
        .read_with(vcx, |i, _| i.caret_bounds())
        .expect("caret");
    let chevron = point(caret.left() - px(14.), caret.center().y);
    vcx.simulate_click(chevron, Modifiers::default());
    settle(&view, vcx, true);
    press(&view, vcx, "cmd-up down");
    let at = input.read_with(vcx, |i, _| i.cursor_offset());
    assert!(at >= "Why\nbecause\n".len(), "caret at {at}");
    // Moving back into it opens it again.
    press(&view, vcx, "cmd-up end right");
    typed(&view, vcx, "so, ");
    assert_eq!(stored(&view, vcx).text, "Why\nso, because\nafter");
}

#[gpui::test]
fn pictures_go_into_the_text_and_change_width(cx: &mut TestAppContext) {
    let _g = serial();
    let (view, _, issue, vcx) = editor(cx);
    let id = Uuid::from_u128(0x9999);
    typed(&view, vcx, "see");
    view.update(vcx, |t, cx| {
        t.place_pictures(issue, false, vec![(id, "shot.png".into())], cx)
    });
    settle(&view, vcx, false);
    typed(&view, vcx, "then");
    let l = stored(&view, vcx);
    assert_eq!(l.text, "see\nshot.png\nthen");
    assert_eq!(l.blocks, [Block::Paragraph, Block::Image, Block::Paragraph]);
    let markdown = model::markdown::to_markdown(&l);
    assert_eq!(markdown, format!("see\n![shot.png](attachment:{id})\nthen"));
    press(&view, vcx, "up end space");
    typed(&view, vcx, "/50");
    press(&view, vcx, "enter");
    let markdown = model::markdown::to_markdown(&stored(&view, vcx));
    assert!(
        markdown.contains(&format!("(attachment:{id}#50)")),
        "{markdown}"
    );
}

#[gpui::test]
fn a_diagram_starts_from_an_example(cx: &mut TestAppContext) {
    let _g = serial();
    let (view, _, _, vcx) = editor(cx);
    typed(&view, vcx, "/diagram");
    press(&view, vcx, "enter");
    let l = stored(&view, vcx);
    assert_eq!(l.blocks, [Block::Diagram; 2]);
    assert!(model::flowchart::Flowchart::parse(&l.text).is_ok(), "{l:?}");
    settle(&view, vcx, true);
}
