//! Rich-text presence: painting of remote collaborators' cursors and selections.
//! Entry point: `TextInput::paint_remote_cursors`; data is pushed via `setters::set_remote_cursors`.
use super::*;

impl TextInput {
    pub(in crate::input) fn paint_remote_cursors(
        &self,
        bounds: Bounds<Pixels>,
        t: &Theme,
        window: &mut Window,
        cx: &mut App,
    ) {
        for rc in &self.remote {
            let off = rc.offset.min(self.content.len());
            let Some(p) = self.position_for_index(off) else {
                continue;
            };
            let col = avatar_color(&rc.name);
            let lh = self.line_height_at(off);
            let origin = point(bounds.left() + p.x, bounds.top() + p.y);
            window.paint_quad(fill(Bounds::new(origin, size(px(2.), lh)), col));
            let style = window.text_style();
            let run = TextRun {
                len: rc.name.len(),
                font: style.font(),
                color: t.colors.accent_fg,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let sh =
                window
                    .text_system()
                    .shape_line(rc.name.clone().into(), t.text.micro, &[run], None);
            let (lw, lhh) = (sh.width + px(8.), px(15.));
            let top = (origin.y - lhh).max(bounds.top() - lhh);
            window.paint_quad(gpui::quad(
                Bounds::new(point(origin.x, top), size(lw, lhh)),
                t.radii.sm,
                col,
                px(0.),
                col,
                gpui::BorderStyle::default(),
            ));
            let _ = sh.paint(
                point(origin.x + px(4.), top),
                lhh,
                gpui::TextAlign::Left,
                None,
                window,
                cx,
            );
        }
    }
}
