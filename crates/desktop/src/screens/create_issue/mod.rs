//! Create-issue modal: title, description, sub-issues, property chips and footer. It doubles as
//! the issue-template editor (`CreateState::template`).
//!
//! Owns: `Tracklet::render_create_overlay`, the `create::*` actions.
//! Entry points: `create_overlay` (called from `root_view`).
//! Depends on: `empty_scene`, `template`, `shared::modal`.
mod draft;
mod empty_scene;
mod template;

use super::*;
use crate::i18n;
use crate::screens::shared::due::{due_label, due_tone};
use gpui::{Div, SharedString, actions};

actions!(create, [PickTemplate]);

impl Tracklet {
    /// Create overlay.
    pub(crate) fn render_create_overlay(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let Some(c) = &self.create else {
            return div().into_any_element();
        };
        let (title, desc, team) = (c.title.clone(), c.desc.clone(), c.team);
        let (prio, assignee, labels, project, state, more) = (
            c.priority,
            c.assignee,
            c.labels.clone(),
            c.project,
            c.state,
            c.create_more,
        );
        let (due, estimate, repeat) = (c.due, c.estimate, c.repeat);
        let name = c.template.as_ref().map(|e| e.name.clone());
        let editing = c.template.as_ref().and_then(|e| e.id).is_some();
        let (template, applied) = (name.is_some(), c.applied.as_ref().map(|a| a.id));
        let sub_issues = c.sub_issues.clone();
        let listing = template || applied.is_some() || !sub_issues.read(cx).text().is_empty();
        // A workspace template has no team, so no statuses to choose from.
        let teamless = team.is_nil();
        let has_text = !title.read(cx).text().is_empty() || !desc.read(cx).text().is_empty();
        let l = self.lookup.clone();
        let team_key = l.team(team).map_or("TEAM".into(), |t| t.key.clone());
        let crumb = match (template, c.parent) {
            (true, _) if editing => i18n::t(i18n::MAC_ISSUES_EDIT_TEMPLATE).into(),
            (true, _) => i18n::t(i18n::MAC_ISSUES_NEW_TEMPLATE).into(),
            (false, Some(p)) => i18n::fill(
                i18n::t(i18n::MAC_ISSUES_NEW_SUB_ISSUE_OF),
                "ident",
                self.identifier_of(p),
            ),
            (false, None) => i18n::t(i18n::MAC_ISSUES_NEW_ISSUE).into(),
        };
        let st = state
            .or_else(|| l.default_state(team).filter(|_| !template))
            .and_then(|s| l.states.get(&s).cloned());
        let sec = t.colors.text_secondary;
        let ghost_btn = |id: &'static str| {
            div()
                .id(id)
                .pressable(if id == "create-close" {
                    i18n::t(i18n::MAC_ISSUES_CLOSE)
                } else {
                    i18n::t(i18n::MAC_ISSUES_EXPAND)
                })
                .size(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .hover_bg(t.colors.row_hover, px(12.))
        };
        let chip_btn = |id: &'static str, key: &'static str, chip: Div| {
            div()
                .id(id)
                // "chip-status" reads "Set status".
                .pressable(format!("Set {}", key.trim_start_matches("chip-")))
                .group(id)
                .relative()
                .cursor_pointer()
                .active(|d| d.opacity(0.8))
                // Hover fill (interactions.md 3.7); one group per chip so only the hovered one lights.
                .child(chip.group_hover(id, |d| d.bg(t.colors.control_hover)))
                .child(ui::anchor_probe(key))
        };
        let status_chip = {
            let (lead, label): (AnyElement, SharedString) = match &st {
                Some(s) => (status_icon(s.kind, s.color, 14.), s.name.clone().into()),
                None => (
                    icon("circle-dot", 14., sec).into_any_element(),
                    if template {
                        i18n::t(i18n::MAC_ISSUES_DEFAULT_STATUS).into()
                    } else {
                        i18n::t(i18n::MAC_ISSUES_STATUS).into()
                    },
                ),
            };
            chip_btn(
                "chip-s",
                "chip-status",
                prop_chip(lead, Some(label), true, cx),
            )
            .on_click(cx.listener(|this, _: &ClickEvent, w, cx| {
                this.open_picker(PickerKind::Status, w, cx)
            }))
        };
        let prio_chip = {
            let label = if prio == 0 {
                i18n::t(i18n::MAC_ISSUES_PRIORITY).to_string()
            } else {
                priority_label(prio).to_string()
            };
            chip_btn(
                "chip-p",
                "chip-priority",
                prop_chip(priority_icon(prio, cx), Some(label.into()), prio != 0, cx),
            )
            .on_click(cx.listener(|this, _: &ClickEvent, w, cx| {
                this.open_picker(PickerKind::Priority, w, cx)
            }))
        };
        let asg_chip = {
            let u = assignee.and_then(|a| l.users.get(&a).cloned());
            let (lead, label): (AnyElement, SharedString) = match &u {
                Some(u) => (
                    avatar(&u.name, u.is_agent, 16.).into_any_element(),
                    u.name.clone().into(),
                ),
                None => (
                    icon("circle-user-round", 14., t.colors.text_tertiary).into_any_element(),
                    i18n::t(i18n::MAC_ISSUES_ASSIGNEE).into(),
                ),
            };
            chip_btn(
                "chip-a",
                "chip-assignee",
                prop_chip(lead, Some(label), u.is_some(), cx),
            )
            .on_click(cx.listener(|this, _: &ClickEvent, w, cx| {
                this.open_picker(PickerKind::Assignee, w, cx)
            }))
        };
        let lab_chip =
            {
                let first = labels.first().and_then(|x| l.labels.get(x).cloned());
                let (lead, label): (AnyElement, Option<SharedString>) = match &first {
                    Some(lb) => (
                        div()
                            .size(px(8.))
                            .rounded_full()
                            .bg(lb.color)
                            .into_any_element(),
                        Some(if labels.len() > 1 {
                            format!("{} +{}", lb.name, labels.len() - 1).into()
                        } else {
                            lb.name.clone().into()
                        }),
                    ),
                    None => (
                        icon("label-oval", 14., t.colors.text_tertiary).into_any_element(),
                        None,
                    ),
                };
                chip_btn(
                    "chip-l",
                    "chip-labels",
                    prop_chip(lead, label, first.is_some(), cx),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, w, cx| {
                    this.open_picker(PickerKind::Label, w, cx)
                }))
            };
        let due_chip = {
            let day = today();
            let (lead, label): (AnyElement, Option<SharedString>) = match due {
                Some(d) => (
                    icon("calendar", 14., due_tone(d, day).color(&t)).into_any_element(),
                    Some(due_label(d, day).into()),
                ),
                None => (
                    icon("calendar", 14., t.colors.text_tertiary).into_any_element(),
                    None,
                ),
            };
            chip_btn(
                "chip-d",
                "chip-due",
                prop_chip(lead, label, due.is_some(), cx),
            )
            .tooltip_with_shortcut(
                i18n::t(i18n::MAC_ISSUES_SET_DUE_DATE),
                crate::keymap::shortcut_for("issue::PickDue"),
            )
            .on_click(
                cx.listener(|this, _: &ClickEvent, w, cx| this.open_picker(PickerKind::Due, w, cx)),
            )
        };
        let estimate_chip = {
            let scale = self.estimate_scale(Some(team));
            let (lead, label): (AnyElement, Option<SharedString>) = match estimate {
                Some(e) => (
                    icon("target", 14., t.colors.text_secondary).into_any_element(),
                    Some(scale.long(e).into()),
                ),
                None => (
                    icon("target", 14., t.colors.text_tertiary).into_any_element(),
                    None,
                ),
            };
            chip_btn(
                "chip-e",
                "chip-estimate",
                prop_chip(lead, label, estimate.is_some(), cx),
            )
            .tooltip_with_shortcut(
                i18n::t(i18n::MAC_ISSUES_SET_ESTIMATE),
                crate::keymap::shortcut_for("issue::PickEstimate"),
            )
            .on_click(cx.listener(|this, _: &ClickEvent, w, cx| {
                this.open_picker(PickerKind::Estimate, w, cx)
            }))
        };
        let repeat_chip = (!template).then(|| {
            let (lead, label): (AnyElement, Option<SharedString>) = match repeat {
                Some((unit, every)) => (
                    icon("repeat", 14., t.colors.text_secondary).into_any_element(),
                    Some(crate::data::cadence_text(unit, every).into()),
                ),
                None => (
                    icon("repeat", 14., t.colors.text_tertiary).into_any_element(),
                    None,
                ),
            };
            chip_btn(
                "chip-r",
                "chip-repeat",
                prop_chip(lead, label, repeat.is_some(), cx),
            )
            .tooltip_with_shortcut(i18n::t(i18n::MAC_ISSUES_REPEAT), None)
            .on_click(cx.listener(|this, _: &ClickEvent, w, cx| {
                this.open_picker(PickerKind::Recurrence, w, cx)
            }))
        });
        let more_chip = {
            let p = project.and_then(|p| l.projects.iter().find(|x| x.id == p).cloned());
            let (lead, label): (AnyElement, Option<SharedString>) = match &p {
                Some(p) => (
                    ui::project_tile(p.icon, p.color.h, 14.).into_any_element(),
                    Some(p.name.clone().into()),
                ),
                None => (
                    icon("ellipsis", 14., t.colors.text_tertiary).into_any_element(),
                    None,
                ),
            };
            chip_btn(
                "chip-m",
                "chip-more",
                prop_chip(lead, label, p.is_some(), cx),
            )
            .on_click(cx.listener(|this, _: &ClickEvent, w, cx| {
                this.open_picker(PickerKind::Project, w, cx)
            }))
        };
        let save_draft = (has_text && !template).then(|| self.render_save_draft(cx));
        let template_chip = (!template)
            .then(|| self.render_template_chip(team, applied, cx))
            .flatten();
        let owner = if template {
            self.render_scope_chip(team, editing, cx)
        } else {
            div()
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
                .child(team_key)
                .into_any_element()
        };
        let name_field = name.map(|n| self.render_template_name(n, cx));
        let sub_field = listing.then(|| self.render_sub_issue_field(sub_issues, cx));
        let body = div()
            .key_context("CreateModal")
            .on_action(cx.listener(|this, _: &PickTemplate, window, cx| {
                if this.create.as_ref().is_some_and(|c| c.template.is_none()) {
                    this.open_picker(PickerKind::Template, window, cx)
                }
            }))
            .capture_key_down(cx.listener(|this, ev: &gpui::KeyDownEvent, window, cx| {
                let k = &ev.keystroke;
                if k.key == "enter" && k.modifiers.platform && k.modifiers.shift {
                    this.submit_create_and_next(window, cx);
                    cx.stop_propagation();
                }
            }))
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(44.))
                    .pt(px(8.))
                    .flex_none()
                    .pl(px(20.))
                    .pr(px(14.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(owner)
                    .child(icon("chevron-right", 12., t.colors.text_tertiary))
                    .child(
                        div()
                            .text_size(t.text.body)
                            .text_color(t.colors.text)
                            .child(crumb),
                    )
                    .children(template_chip)
                    .child(div().flex_1())
                    .children(save_draft)
                    .when(!template, |d| {
                        d.child(ghost_btn("create-expand").child(icon(
                            "expand-arrows",
                            14.,
                            t.colors.text_tertiary,
                        )))
                    })
                    .child(
                        ghost_btn("create-close")
                            .child(icon("x", 16., t.colors.text_tertiary))
                            .on_click(cx.listener(|this, _: &ClickEvent, w, cx| {
                                this.request_close_create(w, cx)
                            })),
                    ),
            )
            .children(name_field)
            .child(
                div()
                    .h(px(36.))
                    .flex_none()
                    .px(px(20.))
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .text_size(px(16.6))
                    .font_weight(FontWeight(600.))
                    .child(title),
            )
            .child(
                div()
                    .id("create-desc")
                    // Template text runs longer than a quick note.
                    .h(px(if listing { 132. } else { 84. }))
                    .flex_none()
                    .px(px(20.))
                    .pt(px(6.))
                    .overflow_y_scroll()
                    .text_size(px(14.6))
                    .line_height(px(24.))
                    .text_color(t.colors.text)
                    .child(desc)
                    .with_scrollbar(),
            )
            .children(sub_field)
            .child(
                div()
                    // One line in a window; on a phone the chips wrap.
                    .map(|d| match self.nav.phone() {
                        true => d.flex_wrap(),
                        false => d.h(px(36.)),
                    })
                    .flex_none()
                    .px(px(12.))
                    .pb(px(12.))
                    .flex()
                    .items_start()
                    .gap(px(6.))
                    .when(!(template && teamless), |d| d.child(status_chip))
                    .child(prio_chip)
                    .child(asg_chip)
                    .child(lab_chip)
                    .when(!template, |d| d.child(due_chip))
                    .child(estimate_chip)
                    .children(repeat_chip)
                    .child(more_chip),
            )
            .child(
                div()
                    .h(px(54.))
                    .flex_none()
                    .px(px(16.))
                    .flex()
                    .items_center()
                    .when(!template, |d| {
                        d.child(
                            div()
                                .size(px(28.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_full()
                                .border_1()
                                .border_color(t.colors.border_panel)
                                .child(icon("paperclip", 14., t.colors.text_tertiary)),
                        )
                    })
                    .child(div().flex_1())
                    .children((!template).then(|| {
                        div()
                            .id("create-more")
                            .pressable_toggled(i18n::t(i18n::MAC_ISSUES_CREATE_MORE), more)
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .mr(px(16.))
                            .cursor_pointer()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child(switch(more, cx))
                            .child(i18n::t(i18n::MAC_ISSUES_CREATE_MORE))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                if let Some(c) = &mut this.create {
                                    c.create_more = !c.create_more;
                                }
                                cx.notify();
                            }))
                    }))
                    .child(
                        div()
                            .id("create-submit")
                            .pressable(if template {
                                i18n::t(i18n::MAC_ISSUES_SAVE_TEMPLATE)
                            } else {
                                i18n::t(i18n::MAC_ISSUES_CREATE_ISSUE)
                            })
                            .h(px(28.))
                            .w(px(if template { 112. } else { 100. }))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .bg(if t.mode == ui::Mode::Light {
                                t.colors.accent.opacity(0.9)
                            } else {
                                t.colors.accent.opacity(0.94)
                            })
                            .text_size(t.text.body)
                            .text_color(t.colors.accent_fg)
                            .font_weight(FontWeight(500.))
                            .cursor_pointer()
                            .hover_bg(t.colors.accent_hover, px(14.))
                            .child(if template {
                                i18n::t(i18n::MAC_ISSUES_SAVE_TEMPLATE)
                            } else {
                                i18n::t(i18n::MAC_ISSUES_CREATE_ISSUE)
                            })
                            .when(ui::probes_enabled(), |d| {
                                d.child(ui::probe("create-submit".to_string()))
                            })
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                let text = this
                                    .create
                                    .as_ref()
                                    .map(|c| c.title.read(cx).text().to_string())
                                    .unwrap_or_default();
                                this.submit_create(text, window, cx);
                            })),
                    ),
            );
        let asking = self.create.as_ref().is_some_and(|c| c.confirm_close);
        let body = body.children(asking.then(|| self.render_close_question(cx)));
        let modal = self.render_modal(
            cx,
            i18n::t(i18n::MAC_ISSUES_NEW_ISSUE),
            metrics::MODAL_W,
            px(100.),
            body,
        );
        let scene = self.render_empty_active_scene(cx);
        let picker = self
            .picker
            .is_some()
            .then(|| self.render_picker_popover(cx));
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .children(scene)
            .child(modal)
            .children(picker)
            .into_any_element()
    }
}
