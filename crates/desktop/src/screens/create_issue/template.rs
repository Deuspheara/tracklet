//! What templates add to the create modal: the template chip, the editor's scope chip and name
//! field, and the sub-issue list.
//!
//! Owns: `Tracklet::{render_template_chip, render_scope_chip, render_template_name,
//! render_sub_issue_field}`.
//! Depends on: `create_issue`, `app::actions::templates`.
use super::*;
use crate::i18n;
use gpui::SharedString;

impl Tracklet {
    /// i18n::t(i18n::MAC_ISSUES_TEMPLATE) in the header of a new issue; absent until a template fits the draft's team.
    pub(super) fn render_template_chip(
        &self,
        team: Uuid,
        applied: Option<Uuid>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let t = theme(cx);
        let found = self.templates_for(Some(team), true);
        if found.is_empty() {
            return None;
        }
        let name = applied.and_then(|id| found.iter().find(|x| x.id == id));
        let label: SharedString = name.map_or(i18n::t(i18n::MAC_ISSUES_TEMPLATE).into(), |x| {
            x.name.clone().into()
        });
        Some(
            div()
                .id("create-template")
                .pressable(i18n::t(i18n::MAC_ISSUES_TEMPLATE))
                .relative()
                .h(px(24.))
                .max_w(px(240.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(6.))
                .rounded_full()
                .border_1()
                .border_color(t.colors.border_subtle)
                .cursor_pointer()
                .hover_bg(t.colors.row_hover, t.radii.pill)
                .text_size(t.text.small)
                .text_color(if applied.is_some() {
                    t.colors.text
                } else {
                    t.colors.text_tertiary
                })
                .child(icon("file-text", 12., t.colors.text_tertiary))
                .child(div().min_w_0().truncate().child(label))
                .child(ui::anchor_probe("chip-template"))
                .tooltip_with_shortcut(
                    i18n::t(i18n::MAC_ISSUES_CREATE_FROM_ATEMPLATE),
                    crate::keymap::shortcut_for("create::PickTemplate"),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, w, cx| {
                    this.open_picker(PickerKind::Template, w, cx)
                }))
                .into_any_element(),
        )
    }

    /// The editor's owner pill: the workspace or a team, chosen only while the template is new.
    pub(super) fn render_scope_chip(
        &self,
        team: Uuid,
        fixed: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let label: SharedString = match self.lookup.team(team) {
            Some(team) => team.key.clone().into(),
            None => i18n::t(i18n::MAC_ISSUES_WORKSPACE).into(),
        };
        div()
            .id("create-scope")
            .pressable(i18n::t(i18n::MAC_ISSUES_TEMPLATE_SCOPE))
            .relative()
            .h(px(24.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded_full()
            .bg(t.colors.popover_field)
            .text_size(t.text.small)
            .font_weight(FontWeight(500.))
            .text_color(t.colors.text_tertiary)
            .child(icon("layers", 12., t.colors.accent))
            .child(label)
            .child(ui::anchor_probe("chip-scope"))
            .when(!fixed, |d| {
                d.cursor_pointer()
                    .hover_bg(t.colors.control_active, t.radii.pill)
                    .child(icon("chevron-down", 12., t.colors.text_tertiary))
                    .on_click(cx.listener(|this, _: &ClickEvent, w, cx| {
                        this.open_picker(PickerKind::TemplateScope, w, cx)
                    }))
            })
            .into_any_element()
    }

    /// The template's own name, above the issue title it fills in.
    pub(super) fn render_template_name(
        &self,
        name: gpui::Entity<ui::TextInput>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        div()
            .mx(px(20.))
            .mt(px(4.))
            .mb(px(8.))
            .h(px(32.))
            .flex_none()
            .px(px(10.))
            .flex()
            .items_center()
            .overflow_hidden()
            .rounded(t.radii.md)
            .border_1()
            .border_color(t.colors.border_strong)
            .text_size(t.text.body)
            .child(div().flex_1().min_w_0().child(name))
            .into_any_element()
    }

    /// Sub-issues created with the issue, one title per line.
    pub(super) fn render_sub_issue_field(
        &self,
        input: gpui::Entity<ui::TextInput>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let n = model::sub_issue_titles(input.read(cx).text()).count();
        let heading = match n {
            0 => i18n::t(i18n::MAC_ISSUES_SUB_ISSUES).to_string(),
            n => i18n::fill(i18n::t(i18n::MAC_ISSUES_SUB_ISSUES_N), "n", n),
        };
        div()
            .mx(px(20.))
            .mb(px(12.))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(4.))
            .border_t_1()
            .border_color(t.colors.border_subtle)
            .pt(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .child(icon("corner-down-right", 12., t.colors.text_tertiary))
                    .child(heading),
            )
            .child(
                div()
                    .id("create-subs")
                    .h(px(80.))
                    .overflow_y_scroll()
                    .text_size(t.text.body)
                    .line_height(px(20.))
                    .text_color(t.colors.text)
                    .child(input)
                    .with_scrollbar(),
            )
            .into_any_element()
    }
}
