//! Markdown on real screens: a description stored as plain markdown offers to be formatted, and a
//! comment shows formatted without being changed.
//!
//! Depends on: `popover_tests` (scene boot).
use super::popover_tests::{boot_scene, serial, settle};
use gpui::{Modifiers, TestAppContext};
use model::richtext::{self, Block};
use model::{ModelKind, Value};
use protocol::Op;
use ui::a11y::named;

#[gpui::test]
fn a_plain_markdown_description_is_formatted_on_request(cx: &mut TestAppContext) {
    let _g = serial();
    let (fx, view, vcx) = boot_scene(cx, (1440., 900.));
    let issue = view.read_with(vcx, |t, _| *t.query.ids().first().expect("an issue"));
    let stored = |fx: &crate::harness::fixtures::Fixture| {
        fx.sync.read(|c| {
            match c
                .pool
                .get(ModelKind::Issue, issue)
                .and_then(|r| r.get("description"))
            {
                Some(Value::Bytes(b)) => b.clone(),
                _ => vec![],
            }
        })
    };
    let old = stored(&fx);
    let len = richtext::to_plain(&old).chars().count();
    let (update, _) = richtext::edit(&old, 0, len, "## Goal\n- ship it");
    view.update(vcx, |t, cx| {
        t.mutate(
            vec![Op::LoroUpdate {
                model: ModelKind::Issue,
                id: issue,
                field: "description".into(),
                update,
            }],
            cx,
        )
    });
    view.update_in(vcx, |t, window, cx| t.open_detail(issue, window, cx));
    settle(&view, vcx, true);
    let button = vcx.update(|window, _| named(window, "Format").bounds());
    vcx.simulate_click(button.center(), Modifiers::default());
    settle(&view, vcx, false);
    let layout = richtext::layout_of(&stored(&fx));
    assert_eq!(layout.text, "Goal\nship it");
    assert_eq!(layout.blocks, [Block::H2, Block::Bullet]);
    view.read_with(vcx, |t, cx| {
        let d = t.detail.as_ref().expect("open");
        assert!(!d.unformatted);
        assert_eq!(d.desc.read(cx).text(), "Goal\nship it");
    });
}
