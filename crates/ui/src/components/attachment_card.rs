//! 48 px attachment strip card and the file card (icon, name, size, progress, actions); `fmt_size`.
//! Props: filename, size, content type, upload progress, trailing actions (`CardSpec`).
//! States: rest, hover (border), uploading (progress), error.
//! Entry points: `attach_card`, `attachment_card`, `fmt_size`, `file_icon`.
use super::icon::icon;
use crate::i18n;
use crate::theme::*;
use gpui::prelude::*;
use gpui::{AnyElement, App, Div, FontWeight, SharedString, Stateful, div, px};

/// Glyph for a content type.
pub fn file_icon(content_type: &str) -> &'static str {
    if content_type.starts_with("image/") {
        "image"
    } else {
        "file-text"
    }
}

/// What a strip card shows.
pub struct CardSpec {
    pub name: SharedString,
    pub content_type: SharedString,
    pub size: i64,
    /// `Some(0..=1)` while uploading.
    pub progress: Option<f32>,
    /// Upload failure text (replaces the size line, tints it).
    pub error: Option<SharedString>,
}

/// 48 px attachment card. The caller adds `.on_click` / `.tooltip` and passes trailing action buttons.
pub fn attach_card(
    id: impl Into<gpui::ElementId>,
    spec: &CardSpec,
    actions: Vec<AnyElement>,
    cx: &App,
) -> Stateful<Div> {
    let t = theme(cx);
    let failed = spec.error.is_some();
    let meta: SharedString = match (&spec.error, spec.progress) {
        (Some(e), _) => e.clone(),
        (None, Some(p)) => {
            format!("{} · {}%", fmt_size(spec.size), (p * 100.).round() as i32).into()
        }
        (None, None) => fmt_size(spec.size).into(),
    };
    div()
        .id(id)
        .relative()
        .h(px(48.))
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(12.))
        .rounded(t.radii.lg)
        .overflow_hidden()
        .bg(t.colors.raised)
        .border_1()
        .border_color(if failed {
            t.colors.danger
        } else {
            t.colors.border_subtle
        })
        .child(icon(
            if failed {
                "file-text"
            } else {
                file_icon(&spec.content_type)
            },
            16.,
            t.colors.text_quaternary,
        ))
        .child(
            div()
                .min_w_0()
                .flex_1()
                .flex()
                .flex_col()
                .child(
                    div()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(t.text.body)
                        .line_height(px(18.))
                        .font_weight(FontWeight(500.))
                        .text_color(t.colors.text)
                        .child(spec.name.clone()),
                )
                .child(
                    div()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(t.text.small)
                        .line_height(px(16.))
                        .text_color(if failed {
                            t.colors.danger
                        } else {
                            t.colors.text_tertiary
                        })
                        .child(meta),
                ),
        )
        .children(actions)
        .when_some(spec.progress, |d, p| {
            d.child(
                div()
                    .absolute()
                    .left_0()
                    .bottom_0()
                    .h(px(2.))
                    .w(gpui::relative(p.clamp(0.02, 1.)))
                    .bg(t.colors.accent),
            )
        })
}

/// "51.52 KB" style size used on attachment cards.
pub fn fmt_size(bytes: i64) -> String {
    let b = bytes.max(0) as f64;
    if b < 1024. {
        i18n::fill(i18n::t(i18n::MAC_UI_BYTES), "n", bytes.max(0))
    } else if b < 1024. * 1024. {
        i18n::fill(
            i18n::t(i18n::MAC_UI_KILOBYTES),
            "n",
            format!("{:.2}", b / 1024.),
        )
    } else {
        i18n::fill(
            i18n::t(i18n::MAC_UI_MEGABYTES),
            "n",
            format!("{:.2}", b / (1024. * 1024.)),
        )
    }
}

/// File card: icon, file name (13/510) and size (12 tertiary).
pub fn attachment_card(filename: &str, size: i64, cx: &App) -> Div {
    let t = theme(cx);
    div()
        .h(px(63.))
        .px(px(16.))
        .flex()
        .items_center()
        .gap(px(14.))
        .rounded(t.radii.lg)
        .bg(t.colors.raised)
        .border_1()
        .border_color(t.colors.border_subtle)
        .child(icon("file-text", 16., t.colors.text_quaternary))
        .child(
            div()
                .min_w_0()
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(14.))
                        .font_weight(FontWeight(500.))
                        .text_color(t.colors.text)
                        .child(filename.to_string()),
                )
                .child(
                    div()
                        .text_size(t.text.small)
                        .text_color(t.colors.text_tertiary)
                        .child(fmt_size(size)),
                ),
        )
}
