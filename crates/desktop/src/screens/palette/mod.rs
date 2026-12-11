//! Command palette overlay (Cmd+K): input, grouped rows, footer.
//!
//! Owns: `Tracklet::render_palette_overlay`.
//! Entry points: `palette_overlay` (called from `root_view`).
//! Depends on: `rows`, `input`, `pages`, `shared::modal`.
mod input;
mod pages;
mod rows;

use super::shared::modal::Tick;
use super::*;
use crate::i18n;
use gpui::relative;

use rows::*;

/// Height of a result row, the gap between rows and the tallest the list gets.
const ROW_H: f32 = 42.;
const LIST_GAP: f32 = 4.;
const LIST_MAX_H: f32 = 360.;

impl Tracklet {
    /// Palette overlay.
    pub(crate) fn render_palette_overlay(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let pill = self.render_context_pill(cx);
        let onboarding = cx.has_global::<ui::OnboardingMode>();
        let mut items = self.palette_items.clone();
        if onboarding {
            items.truncate(5);
        }
        let mut rows: Vec<AnyElement> = vec![];
        // Natural height of the rows, so the list can ease to it as results change.
        let mut list_h = 0.;
        let mut cursor_row = 0;
        let mut last_group = "";
        for (i, it) in items.into_iter().enumerate() {
            let (group, ic) = palette_meta(&it.cmd);
            if group != last_group {
                let first = last_group.is_empty();
                last_group = group;
                if !first && !onboarding {
                    list_h += 28. + LIST_GAP;
                    rows.push(
                        div()
                            .h(px(28.))
                            .flex_none()
                            .px(px(12.))
                            .pt(px(if rows.is_empty() { 0. } else { 8. }))
                            .flex()
                            .items_center()
                            .text_size(t.text.small)
                            .font_weight(FontWeight(500.))
                            .text_color(t.colors.text_tertiary)
                            .child(group)
                            .into_any_element(),
                    );
                }
            }
            let cmd = it.cmd.clone();
            let sel = i == self.palette_sel;
            let hint = if it.hint == "issue" || it.hint.is_empty() {
                div().into_any_element()
            } else {
                div()
                    .flex()
                    .gap(px(4.))
                    .children(keycaps(&it.hint, cx))
                    .into_any_element()
            };
            let lead = icon(
                ic,
                14.,
                if sel {
                    t.colors.text
                } else {
                    t.colors.text_secondary.opacity(0.92)
                },
            )
            .into_any_element();
            if sel {
                // The first row keeps its group heading in view.
                cursor_row = if i == 0 { 0 } else { rows.len() };
            }
            list_h += ROW_H + LIST_GAP;
            rows.push(self.render_option_row(
                i,
                ROW_H,
                sel,
                Some(lead),
                it.label,
                Tick::None,
                hint,
                cx,
                move |this, window, cx| {
                    this.close_overlay(window, cx);
                    this.run_cmd(cmd.clone(), window, cx);
                },
            ));
        }
        if rows.is_empty() {
            let q = self.palette.read(cx).text().to_string();
            list_h = 48. + LIST_GAP;
            rows.push(
                div()
                    .h(px(48.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(t.text.body)
                    .text_color(t.colors.text_tertiary)
                    .child(i18n::fill(
                        i18n::t(i18n::MAC_SHELL_NO_RESULTS_FOR),
                        "query",
                        &q,
                    ))
                    .into_any_element(),
            );
        }
        self.palette_reveal.follow(self.palette_sel, cursor_row);
        let body = div()
            .flex()
            .flex_col()
            .min_h_0()
            .key_context("Palette")
            .on_action(cx.listener(|this, _: &PaletteNext, _, cx| {
                this.palette_sel =
                    (this.palette_sel + 1).min(this.palette_items.len().saturating_sub(1));
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &PalettePrev, _, cx| {
                this.palette_sel = this.palette_sel.saturating_sub(1);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ui::input::Down, _, cx| {
                this.palette_sel =
                    (this.palette_sel + 1).min(this.palette_items.len().saturating_sub(1));
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ui::input::Up, _, cx| {
                this.palette_sel = this.palette_sel.saturating_sub(1);
                cx.notify();
            }))
            .children(pill)
            .child(
                div()
                    .px(px(16.))
                    .h(px(52.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .border_b_1()
                    .border_color(t.colors.border_subtle)
                    .text_size(if onboarding {
                        t.text.body
                    } else {
                        t.text.title
                    })
                    .child(self.palette.clone()),
            )
            .child(shared::list_height::eased_list(
                "palette-list-height",
                // The gap after the last row is not drawn; the padding is.
                list_h - LIST_GAP + if onboarding { 6. } else { 12. },
                LIST_MAX_H,
                ui::list_box(div().id("palette-list"), i18n::t(i18n::MAC_SHELL_COMMANDS))
                    .p(px(6.))
                    .when(onboarding, |d| d.pb_0())
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap(px(LIST_GAP))
                    .overflow_y_scroll()
                    .children(rows),
                &self.palette_reveal.handle,
            ));
        if onboarding {
            return self.render_onboarding_page(body, cx);
        }
        self.render_modal(
            cx,
            i18n::t(i18n::MAC_SHELL_COMMAND_MENU),
            metrics::PALETTE_W,
            relative(0.258),
            body,
        )
    }
}
