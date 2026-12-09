//! Component gallery view (`View::Gallery`): typography, colours and widget samples for design review.
//!
//! Owns: `render_gallery`.
//! Entry points: `Tracklet::render_gallery` (called by the root view).
//! Depends on: `ui` components only.
use super::*;

impl Tracklet {
    /// The scrollable gallery page.
    pub(crate) fn render_gallery(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let section = |title: &str| {
            div()
                .mt(px(24.))
                .mb(px(8.))
                .text_size(t.text.small)
                .font_weight(FontWeight(500.))
                .text_color(t.colors.text_tertiary)
                .child(title.to_string())
        };
        let row = || div().flex().items_center().gap(px(16.));
        let sample = |w: f32, label: &str| {
            div()
                .text_size(t.text.body)
                .font_weight(FontWeight(w))
                .child(format!("{label} {w}"))
        };
        div()
            .id("gallery")
            .flex_1()
            .overflow_y_scroll()
            .p(px(24.))
            .flex()
            .flex_col()
            .child(section("Typography (Inter Variable)"))
            .child(row().children([400., 450., 510., 600., 700.].map(|w| sample(w, "Weight"))))
            .child(
                row()
                    .child(
                        div()
                            .text_size(px(22.))
                            .font_weight(FontWeight(600.))
                            .child("Title 22/600"),
                    )
                    .child(div().text_size(px(15.)).child("Body 15"))
                    .child(
                        div()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child("Meta 12 tertiary"),
                    ),
            )
            .child(section("Status"))
            .child(row().children((0..5).map(|k| status_icon(k, t.colors.text_secondary, 14.))))
            .child(section("Priority"))
            .child(row().children((0..5).map(|p| priority_icon(p, cx))))
            .child(section("Chips, badges, keys, avatars"))
            .child(
                row()
                    .child(chip("Bug", t.colors.danger, cx))
                    .child(chip("Improvement", t.colors.info, cx))
                    .child(badge("agent", cx))
                    .child(kbd("⌘K", cx))
                    .child(kbd("C", cx))
                    .child(avatar("Ada Moreau", false, 20.))
                    .child(avatar("Triage Bot", true, 20.)),
            )
            .child(section("Companions, faces, project tiles"))
            .child(row().children(CHARACTERS.iter().enumerate().map(|(i, c)| {
                companion(
                    c,
                    FACES[i],
                    [0.68, 0.96, 0.44, 0.08, 0.57, 0.8][i],
                    i == 4,
                    34.,
                )
            })))
            .child(row().children(FACES.iter().map(|f| companion("cat", f, 0.68, false, 34.))))
            .child(row().children(
                model::PROJECT_ICONS.iter().enumerate().map(|(i, s)| {
                    project_tile(s, [0.61, 0.78, 0.07, 0.46, 0.92, 0.12][i % 6], 34.)
                }),
            ))
            .child(
                row().children((0..6).map(|i| companion(CHARACTERS[i], "wink", 0.68, false, 16.))),
            )
            .child(section("Buttons"))
            .child(
                row()
                    .child(
                        div()
                            .h(px(28.))
                            .px(px(12.))
                            .flex()
                            .items_center()
                            .rounded_full()
                            .bg(t.colors.accent)
                            .text_color(t.colors.accent_fg)
                            .text_size(t.text.small)
                            .font_weight(FontWeight(500.))
                            .child("Primary"),
                    )
                    .child(
                        div()
                            .h(px(28.))
                            .px(px(12.))
                            .flex()
                            .items_center()
                            .rounded_full()
                            .bg(t.colors.control)
                            .border_1()
                            .border_color(t.colors.border_strong)
                            .text_size(t.text.small)
                            .font_weight(FontWeight(500.))
                            .child("Secondary"),
                    )
                    .child(
                        div()
                            .h(px(28.))
                            .px(px(12.))
                            .flex()
                            .items_center()
                            .rounded_full()
                            .text_size(t.text.small)
                            .font_weight(FontWeight(500.))
                            .text_color(t.colors.text_secondary)
                            .child("Ghost"),
                    )
                    .child(
                        div()
                            .h(px(28.))
                            .px(px(12.))
                            .flex()
                            .items_center()
                            .rounded_full()
                            .bg(t.colors.danger)
                            .text_color(t.colors.accent_fg)
                            .text_size(t.text.small)
                            .font_weight(FontWeight(500.))
                            .child("Danger"),
                    ),
            )
            .child(section("Lucide icons"))
            .child(
                row().children(
                    [
                        "inbox",
                        "search",
                        "plus",
                        "filter",
                        "bell",
                        "star",
                        "calendar",
                        "link",
                        "git-branch",
                        "paperclip",
                        "settings",
                        "users",
                    ]
                    .map(|n| icon(n, 16., t.colors.text_secondary)),
                ),
            )
            .with_scrollbar()
            .into_any_element()
    }
}
