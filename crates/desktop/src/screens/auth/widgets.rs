//! Shared building blocks of the auth screens: buttons, links, fields, headings, corners.
//!
//! Owns: `CORNER_TOP`, `Look`, `action_button`, `spinner`, `text_link`, `keycap`, form/tutorial headings on `AuthView`.
//! Entry points: `action_button`, `text_link`, `AuthView::field`.
//! Depends on: `state`.
use super::state::*;
use crate::i18n;
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, ClickEvent, Context, Div, ElementId, Entity,
    FontWeight, Image, ImageFormat, IntoElement, ParentElement, Stateful, Styled, Transformation,
    Window, div, img, percentage, prelude::*, px,
};
use std::sync::Arc;
use std::time::Duration;
use ui::{Pressable as _, TextInput, icon, metrics, theme};

/// Top of the corner controls: below the room the window buttons take.
pub(super) const CORNER_TOP: f32 = metrics::TITLE_BAR_H + 8.;

/// The app icon (`assets/icon.svg`, in its own colours) as an image rasterised for `size`
/// logical pixels.
pub(crate) fn app_icon(size: f32) -> Arc<Image> {
    let svg = include_str!("../../../../../assets/icon.svg").replacen(
        r#"width="824" height="824""#,
        &format!(r#"width="{size}" height="{size}""#),
        1,
    );
    Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes()))
}

/// `text` with "e-mail" kept on one line (a non-breaking hyphen).
fn unbroken(text: &str) -> String {
    text.replace("e-mail", "e\u{2011}mail")
}

/// `Look` variants.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Look {
    Accent,
    Neutral,
}

/// Full-width action button (49 px on the sign-in column). Loading replaces the label with a
/// 14 px spinner and disables the button.
pub(crate) fn action_button(
    id: impl Into<ElementId>,
    label: &str,
    look: Look,
    busy: bool,
    w: f32,
    h: f32,
    cx: &App,
) -> Stateful<Div> {
    let t = theme(cx);
    let c = t.colors;
    let (bg, hover, fg, border) = match look {
        Look::Accent => (c.accent, c.accent_hover, c.accent_fg, c.accent),
        Look::Neutral => (c.popover, c.popover_hover, c.text, c.border_subtle),
    };
    let content: AnyElement = if busy {
        spinner(fg)
    } else {
        div().child(label.to_string()).into_any_element()
    };
    div()
        .id(id)
        .pressable(label.to_string())
        .w(px(w))
        .h(px(h))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(t.radii.md)
        .border_1()
        .border_color(border)
        .bg(bg)
        .text_size(t.text.body)
        .font_weight(if look == Look::Accent {
            FontWeight(500.)
        } else {
            FontWeight(400.)
        })
        .text_color(fg)
        .child(content)
        .when(look == Look::Neutral, |d| d.shadow_sm())
        .tab_index(0)
        .focus_visible(move |s| s.border_color(c.text_tertiary))
        .when(busy, |d| d.opacity(0.8))
        .when(!busy, |d| d.cursor_pointer().hover(move |s| s.bg(hover)))
}

/// Spinner.
pub(crate) fn spinner(color: gpui::Hsla) -> AnyElement {
    let s = icon("spinner", 14., color);
    if ui::reduce_motion() {
        return s.into_any_element();
    }
    s.with_animation(
        "auth-spinner",
        Animation::new(Duration::from_millis(800)).repeat(),
        |s, d| s.with_transformation(Transformation::rotate(percentage(d))),
    )
    .into_any_element()
}

/// Secondary text link (`Back to login`, `Skip`).
pub(crate) fn text_link(id: impl Into<ElementId>, label: &str, cx: &App) -> Stateful<Div> {
    let t = theme(cx);
    let c = t.colors;
    div()
        .id(id)
        .pressable(label.to_string())
        .text_size(t.text.small)
        .font_weight(FontWeight(500.))
        .text_color(c.text_secondary)
        .cursor_pointer()
        .tab_index(0)
        .hover(move |s| s.text_color(c.text))
        .focus_visible(move |s| s.text_color(c.text))
        .child(label.to_string())
}

impl AuthView {
    /// Field.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_field(
        &self,
        id: &'static str,
        inp: &Entity<TextInput>,
        f: Field,
        w: f32,
        h: f32,
        lead: Option<&str>,
        mono: bool,
        window: &Window,
        cx: &App,
    ) -> Div {
        let t = theme(cx);
        let c = t.colors;
        let err = self.error.as_ref().filter(|(ef, _)| *ef == f);
        let focused = inp.read(cx).is_focused(window);
        let target = inp.clone();
        let multiline = h > 60.;
        div()
            .w(px(w))
            .flex()
            .flex_col()
            .child(
                div()
                    .id(id)
                    .silent()
                    .w(px(w))
                    .h(px(h))
                    .px(px(12.))
                    .flex()
                    .gap(px(2.))
                    .when(multiline, |d| d.pt(px(10.)).items_start())
                    .when(!multiline, |d| d.items_center())
                    .rounded(t.radii.md)
                    .border_1()
                    .border_color(if err.is_some() {
                        c.danger
                    } else if focused {
                        c.border_focus
                    } else {
                        c.border_subtle
                    })
                    .bg(c.input.blend(c.surface.opacity(0.5)))
                    .text_size(t.text.body)
                    .text_color(c.text)
                    .when(mono, |d| d.font_family(ui::input::FONT_MONO))
                    .when(err.is_none() && !focused, |d| {
                        d.hover(move |s| s.border_color(c.text_quaternary))
                    })
                    .on_click(move |_, window, cx| target.update(cx, |i, cx| i.focus(window, cx)))
                    .children(lead.map(|l| {
                        div()
                            .flex_none()
                            .text_color(c.text_quaternary)
                            .child(l.to_string())
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .child(inp.clone()),
                    ),
            )
            .children(err.map(|(_, m)| {
                div()
                    .mt(px(6.))
                    .text_size(t.text.small)
                    .text_color(c.danger)
                    .child(unbroken(m))
            }))
    }

    /// Label.
    pub(crate) fn render_label(&self, text: &str, cx: &App) -> Div {
        let t = theme(cx);
        div()
            .mb(px(6.))
            .text_size(t.text.small)
            .font_weight(FontWeight(500.))
            .text_color(t.colors.text_secondary)
            .child(text.to_string())
    }

    /// Banner view.
    pub(crate) fn render_banner(&self, cx: &App) -> Option<Div> {
        let t = theme(cx);
        let c = t.colors;
        self.banner.as_ref().map(|m| {
            div()
                .w(px(COL_W))
                .min_h(px(36.))
                .mb(px(16.))
                .px(px(12.))
                .py(px(8.))
                .flex()
                .items_center()
                .rounded(t.radii.md)
                .bg(c.control)
                .border_1()
                .border_color(c.border_strong)
                .text_size(t.text.small)
                .text_color(c.text_secondary)
                // A bare string in a flex row never wraps and runs out of the box.
                .child(div().flex_1().min_w_0().child(unbroken(m)))
        })
    }

    /// "on <host>" under a sign-in heading, when the server is not this machine.
    pub(crate) fn render_server_line(&self, cx: &App) -> Option<Div> {
        let t = theme(cx);
        self.server_label.as_ref().map(|host| {
            div()
                .mt(px(8.))
                .w(px(COL_W))
                .flex()
                .justify_center()
                .text_size(t.text.small)
                .text_color(t.colors.text_quaternary)
                .child(crate::i18n::fill(
                    crate::i18n::t(crate::i18n::AUTH_ON_SERVER),
                    "host",
                    host,
                ))
        })
    }

    /// The app's icon.
    pub(crate) fn render_logo(&self) -> Div {
        div()
            .size(px(MARK))
            .flex_none()
            .child(img(app_icon(MARK)).size(px(MARK)))
    }

    /// Heading.
    pub(crate) fn render_heading(&self, s: &str, cx: &App) -> Div {
        let t = theme(cx);
        div()
            .mt(px(32.))
            .text_size(px(17.8))
            .line_height(px(24.))
            .font_weight(FontWeight(400.))
            .text_color(t.colors.text)
            .text_center()
            .child(s.to_string())
    }

    /// Paragraph.
    pub(crate) fn render_paragraph(&self, lines: Vec<AnyElement>, cx: &App) -> Div {
        let t = theme(cx);
        div()
            .mt(px(24.))
            .w(px(COL_W))
            .flex()
            .flex_col()
            .items_center()
            .text_size(t.text.body)
            .line_height(px(19.5))
            .text_color(t.colors.text_tertiary)
            .text_center()
            .children(lines)
    }

    /// Pagination.
    pub(crate) fn render_pagination(&self, cx: &App) -> Option<Div> {
        let i = self.step.dot()?;
        let c = theme(cx).colors;
        Some(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(35.))
                .flex()
                .justify_center()
                .gap(px(22.))
                .children((0..7).map(move |n| {
                    div().size(px(6.)).rounded_full().bg(if n == i {
                        c.text_tertiary
                    } else {
                        c.border_strong
                    })
                })),
        )
    }

    /// Corners.
    pub(crate) fn render_corners(&self, cx: &App) -> Vec<AnyElement> {
        if self.step != Step::Code {
            return vec![];
        }
        let t = theme(cx);
        let c = t.colors;
        vec![
            div()
                .absolute()
                .top(px(CORNER_TOP))
                .right(px(24.))
                .flex()
                .flex_col()
                .items_end()
                .gap(px(3.))
                .text_size(t.text.small)
                .text_color(c.text_tertiary)
                .child(crate::i18n::t(crate::i18n::AUTH_SIGNING_IN_AS))
                .child(div().text_color(c.text).child(self.sent_to.clone()))
                .into_any_element(),
        ]
    }
}

/// Keycap.
pub(crate) fn keycap(label: &str, size: f32, font: f32, cx: &App) -> Div {
    let t = theme(cx);
    let c = t.colors;
    div()
        .size(px(size))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(10.))
        .bg(c.raised)
        .border_1()
        .border_color(c.border_subtle)
        .text_size(px(font))
        .text_color(c.text_secondary)
        .child(label.to_string())
}

impl AuthView {
    /// Form head.
    pub(crate) fn render_form_head(&self, title: &str, sub: &str, cx: &App) -> Div {
        let t = theme(cx);
        let c = t.colors;
        div()
            .w(px(FORM_W))
            .flex()
            .flex_col()
            .child(
                div()
                    .text_size(px(20.))
                    .line_height(px(28.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c.text)
                    .child(title.to_string()),
            )
            .child(
                div()
                    .mt(px(8.))
                    .mb(px(28.))
                    .text_size(t.text.body)
                    .line_height(px(19.5))
                    .text_color(c.text_tertiary)
                    .child(sub.to_string()),
            )
    }

    /// Tutorial title.
    pub(crate) fn render_tutorial_title(&self, title: &str, sub: &str, cx: &App) -> Div {
        let t = theme(cx);
        let c = t.colors;
        div()
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .text_size(px(20.))
                    .line_height(px(28.))
                    .font_weight(FontWeight(500.))
                    .text_color(c.text)
                    .child(title.to_string()),
            )
            .child(
                div()
                    .mt(px(12.))
                    .text_size(px(14.))
                    .text_color(c.text_tertiary)
                    .child(sub.to_string()),
            )
    }

    /// Continue link.
    pub(crate) fn render_continue_link(
        &self,
        id: &'static str,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let t = theme(cx);
        let c = t.colors;
        div()
            .id(id)
            .pressable(i18n::t(i18n::MAC_ONBOARDING_CONTINUE))
            .mt(px(62.))
            .text_size(px(14.))
            .font_weight(FontWeight(500.))
            .text_color(c.text)
            .cursor_pointer()
            .tab_index(0)
            .hover(move |s| s.text_color(c.text_secondary))
            .child(i18n::t(i18n::MAC_ONBOARDING_CONTINUE))
            .on_click(cx.listener(|this, _: &ClickEvent, w, cx| this.submit(w, cx)))
    }
}
