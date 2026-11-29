//! Drag payload and drag ghost shown while moving an issue between rows, columns or groups.
//!
//! Owns: `DragIssue`, `Ghost`.
//! Entry points: `DragIssue` (drag source/drop target payload), `Ghost` (drag view).
//! Depends on: `ui` theme tokens.
use super::*;

/// `DragIssue` state.
#[derive(Clone)]
pub struct DragIssue(pub Uuid, pub String);
/// `Ghost` state.
pub(crate) struct Ghost(pub(crate) String);
impl Render for Ghost {
    fn render(&mut self, _w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        div()
            // A drag view is a root of its own: it inherits no font from the window.
            .font_family(ui::FONT_UI)
            .px(px(10.))
            .py(px(6.))
            .rounded(t.radii.md)
            .bg(t.colors.raised)
            .border_1()
            .border_color(t.colors.accent)
            .text_color(t.colors.text)
            .text_size(t.text.body)
            .child(self.0.clone())
    }
}
