//! Anchored popover variant of the picker (opened from a chip or the properties rail).
//!
//! Owns: `Tracklet::render_picker_popover`.
//! Entry points: `picker_popover`.
//! Depends on: `pickers::rows`.
use super::*;
use crate::i18n;
use gpui::{Div, relative};

/// What assistive technology calls the picker's list.
fn picker_name(kind: &PickerKind) -> &'static str {
    match kind {
        PickerKind::Status => i18n::t(i18n::MAC_LISTS_STATUS),
        PickerKind::Priority => i18n::t(i18n::MAC_LISTS_PRIORITY),
        PickerKind::Assignee => i18n::t(i18n::MAC_LISTS_ASSIGNEE),
        PickerKind::Label => i18n::t(i18n::MAC_LISTS_LABELS),
        PickerKind::Project => i18n::t(i18n::MAC_LISTS_PROJECT),
        PickerKind::Cycle => i18n::t(i18n::MAC_LISTS_CYCLE),
        PickerKind::Milestone => i18n::t(i18n::MAC_LISTS_MILESTONE),
        PickerKind::Delegate => i18n::t(i18n::MAC_LISTS_DELEGATE),
        PickerKind::Due => i18n::t(i18n::MAC_LISTS_DUE_DATE),
        PickerKind::Estimate => i18n::t(i18n::MAC_LISTS_ESTIMATE),
        PickerKind::GoTo(_) => i18n::t(i18n::MAC_LISTS_GO_TO),
        PickerKind::Template => i18n::t(i18n::MAC_LISTS_TEMPLATES),
        PickerKind::TemplateScope => i18n::t(i18n::MAC_LISTS_TEMPLATE_TEAM),
        PickerKind::Team => i18n::t(i18n::MAC_LISTS_TEAM),
        PickerKind::Parent => i18n::t(i18n::MAC_LISTS_PARENT_ISSUE),
        PickerKind::RelationType => i18n::t(i18n::MAC_LISTS_RELATION_TYPE),
        PickerKind::Relation(_) => i18n::t(i18n::MAC_LISTS_RELATED_ISSUE),
        PickerKind::Agent => i18n::t(i18n::MAC_LISTS_CODING_AGENT),
        PickerKind::Recurrence => i18n::t(i18n::MAC_LISTS_REPEAT),
        PickerKind::Reminder => i18n::t(i18n::MAC_LISTS_REMINDER),
    }
}

impl Tracklet {
    /// Picker popover.
    pub(crate) fn render_picker_popover(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let Some(p) = &self.picker else {
            return div().into_any_element();
        };
        let (kind, input, anchor, in_palette, for_create) = (
            p.kind.clone(),
            p.input.clone(),
            p.anchor,
            p.in_palette,
            p.for_create,
        );
        let key = match kind {
            PickerKind::Status => "S",
            PickerKind::Priority => "P",
            PickerKind::Assignee => "A",
            PickerKind::Label => "L",
            PickerKind::Project => "",
            PickerKind::Cycle => "",
            PickerKind::Milestone => "",
            PickerKind::Delegate => "",
            PickerKind::Due => "D",
            PickerKind::Estimate => "E",
            PickerKind::GoTo(_) => "⌥↓",
            PickerKind::Template => "⇧⌘T",
            PickerKind::Agent => "W O",
            PickerKind::Recurrence | PickerKind::Reminder => "",
            PickerKind::TemplateScope => "",
            PickerKind::Team
            | PickerKind::Parent
            | PickerKind::RelationType
            | PickerKind::Relation(_) => "",
        };
        let (rows, cursor_row) = self.render_picker_rows(in_palette, cx);
        if let Some(p) = &self.picker {
            self.picker_reveal.follow(p.sel, cursor_row);
        }
        let arrows = |cx: &mut Context<Self>, body: Div| {
            body.on_action(cx.listener(|this, _: &ui::input::Down, _, cx| {
                if let Some(p) = &mut this.picker {
                    p.sel = (p.sel + 1).min(p.shown.len().saturating_sub(1));
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ui::input::Up, _, cx| {
                if let Some(p) = &mut this.picker {
                    p.sel = p.sel.saturating_sub(1);
                }
                cx.notify();
            }))
        };
        // A switcher opened from elsewhere (`O P` on another page) has no crumb to hang from.
        let centred = matches!(kind, PickerKind::GoTo(_))
            && self.picker_target(&kind, for_create, cx).is_none();
        if in_palette || centred {
            let pill = self.render_context_pill(cx);
            let shell = div().flex().flex_col().min_h_0().key_context("Palette");
            let body = arrows(cx, shell)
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
                        .text_size(t.text.title)
                        .child(input),
                )
                .child(
                    ui::list_box(div().id("picker-list"), picker_name(&kind))
                        .p(px(6.))
                        .max_h(px(360.))
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .overflow_y_scroll()
                        .track_scroll(&self.picker_reveal.handle)
                        .children(rows)
                        .with_scrollbar_for(&self.picker_reveal.handle),
                );
            return self.render_modal(
                cx,
                i18n::t(i18n::MAC_LISTS_CHOOSE),
                metrics::PALETTE_W,
                relative(0.258),
                body,
            );
        }
        let width = match kind {
            PickerKind::Assignee => 224.,
            PickerKind::Due => crate::app::DATE_W,
            PickerKind::Parent | PickerKind::Relation(_) | PickerKind::GoTo(_) => 320.,
            PickerKind::Template => 280.,
            _ => metrics::PICKER_W,
        };
        if matches!(kind, PickerKind::Due) {
            let body = self.render_date_body(cx);
            return self.anchored_picker(
                ui::popover_shell(width, cx).child(body),
                &kind,
                anchor,
                for_create,
                cx,
            );
        }
        let panel = arrows(cx, ui::popover_shell(width, cx))
            .child(
                div()
                    .h(px(36.))
                    .flex_none()
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(t.text.body)
                    .child(div().flex_1().min_w_0().overflow_hidden().child(input))
                    .when(!key.is_empty(), |d| {
                        d.child(
                            shortcut_chip(key, cx)
                                .h(px(16.))
                                .min_w(px(16.))
                                .text_size(px(10.)),
                        )
                    }),
            )
            .child(
                ui::list_box(div().id("picker-list"), picker_name(&kind))
                    .max_h(px(320.))
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .track_scroll(&self.picker_reveal.handle)
                    .children(rows)
                    .with_scrollbar_for(&self.picker_reveal.handle),
            );
        self.anchored_picker(panel, &kind, anchor, for_create, cx)
    }

    /// Float `panel` on its anchor (chip, rail row or list row): the primitive re-resolves the
    /// bounds every frame, flips, fits inside the window and catches the outside click.
    fn anchored_picker(
        &mut self,
        panel: Div,
        kind: &PickerKind,
        anchor: Option<gpui::Point<gpui::Pixels>>,
        for_create: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (target, align) = self.picker_target(kind, for_create, cx).unwrap_or_else(|| {
            let at = anchor.unwrap_or_else(|| gpui::point(px(520.), px(140.)));
            (ui::Target::Point(at), ui::Align::Start)
        });
        ui::anchored_popover("picker-pop", target, panel)
            .align(align)
            .esc_dismisses(false)
            .exit(shared::popover::exit_dur())
            .on_dismiss(shared::popover::dismiss_with(
                cx,
                move |this, window, cx| {
                    if for_create {
                        this.close_picker(window, cx)
                    } else {
                        this.close_overlay(window, cx)
                    }
                },
            ))
            .into_any_element()
    }
}
