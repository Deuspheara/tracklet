//! The page of one initiative: header actions, title, summary, property chips, description,
//! rolled-up progress, its projects and its status updates.
//!
//! Owns: `render_initiative_detail`. Project rows and updates live in `parts`.
//! Entry points: `Tracklet::render_initiative_detail` (`View::Initiative`).
//! Depends on: `actions` (menus, dialogs, restore), `parts`.
use super::*;
use crate::data::{health_from_i64, initiative_status};
use crate::i18n;
use crate::screens::projects::label_dot;
use gpui::Div;

impl Tracklet {
    pub(crate) fn render_initiative_detail(
        &mut self,
        id: Uuid,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(r) = self.initiative(id) else {
            return self.render_initiative_missing(cx);
        };
        // Every block is a direct child of the scroll container, so the cursor can be revealed.
        let mut blocks: Vec<AnyElement> = vec![
            self.initiative_title(&r, cx),
            self.initiative_chips(&r, cx),
            self.initiative_description(&r, cx),
            self.initiative_progress(id, cx),
            self.initiative_sub_section(id, cx),
        ];
        let (rows, cursor) = self.initiative_project_section(id, cx);
        let first_row = blocks.len();
        blocks.extend(rows);
        blocks.push(self.initiative_update_section(id, cx));
        let cursor = cursor.map(|i| first_row + i);
        if let Some(at) = cursor.filter(|_| std::mem::take(&mut self.init_ui.reveal)) {
            self.init_ui.scroll.scroll_to_item(at);
        }
        div()
            .id("initiative-detail")
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .children(r.deleted.then(|| self.initiative_deleted_banner(id, cx)))
            .child(
                div()
                    .id("initiative-page")
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .pt(px(40.))
                    .pb(px(48.))
                    .overflow_y_scroll()
                    .track_scroll(&self.init_ui.scroll)
                    .children(blocks)
                    .with_scrollbar_for(&self.init_ui.scroll),
            )
            .children(self.render_initiative_menu(cx))
            .into_any_element()
    }

    /// One block of the page column.
    pub(super) fn initiative_block() -> Div {
        div()
            .w_full()
            .max_w(px(metrics::CONTENT_MAX))
            .flex_none()
            .px(px(24.))
    }

    /// A section heading with an optional action on the right.
    pub(super) fn initiative_heading(
        label: &'static str,
        action: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> Div {
        let t = theme(cx);
        div()
            .mt(px(32.))
            .mb(px(8.))
            .h(px(28.))
            .flex()
            .items_center()
            .justify_between()
            .text_size(t.text.body)
            .font_weight(FontWeight(600.))
            .text_color(t.colors.text)
            .child(label)
            .children(action)
    }

    fn initiative_title(&mut self, r: &InitiativeRow, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let id = r.id;
        let edit = cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.open_initiative_dialog(Some(id), window, cx)
        });
        Self::initiative_block()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(self.initiative_glyph(r.color, 32.))
                    .child(
                        div()
                            .id("init-name")
                            .pressable(i18n::fill(
                                i18n::t(i18n::MAC_INITIATIVES_EDIT_NAMED),
                                "name",
                                &r.name,
                            ))
                            .relative()
                            .when(ui::probes_enabled(), |d| {
                                d.child(ui::probe("init-name".to_string()))
                            })
                            .min_w_0()
                            .flex_1()
                            .cursor_pointer()
                            .rounded(t.radii.md)
                            .hover_bg(t.colors.row_hover, t.radii.md)
                            .font_family(ui::FONT_DISPLAY)
                            .text_size(px(22.))
                            .line_height(px(28.))
                            .font_weight(FontWeight(600.))
                            .text_color(t.colors.text)
                            .child(r.name.clone())
                            .on_click(edit),
                    ),
            )
            .child(
                div()
                    .id("init-summary")
                    .pressable(i18n::t(i18n::MAC_INITIATIVES_EDIT_SUMMARY))
                    .mt(px(8.))
                    .cursor_pointer()
                    .rounded(t.radii.md)
                    .hover_bg(t.colors.row_hover, t.radii.md)
                    .text_size(px(15.))
                    .text_color(if r.summary.is_empty() {
                        t.colors.text_quaternary
                    } else {
                        t.colors.text_tertiary
                    })
                    .child(if r.summary.is_empty() {
                        i18n::t(i18n::MAC_INITIATIVES_ADD_ASHORT_SUMMARY).to_string()
                    } else {
                        r.summary.clone()
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_initiative_dialog(Some(id), window, cx)
                    })),
            )
            .into_any_element()
    }

    /// A 28 px property chip; `key` is its element id and menu anchor.
    fn initiative_chip(
        &self,
        key: &'static str,
        lead: AnyElement,
        label: String,
        open: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let t = theme(cx);
        div()
            .id(key)
            .pressable(label.clone())
            .relative()
            .child(ui::trigger_bounds(key))
            .h(px(28.))
            .px(px(10.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .rounded_full()
            .border_1()
            .border_color(if open {
                t.colors.border_strong
            } else {
                t.colors.border_subtle
            })
            .text_size(t.text.small)
            .font_weight(FontWeight(500.))
            .text_color(t.colors.text_secondary)
            .cursor_pointer()
            .hover(|d| d.text_color(t.colors.text))
            .hover_bg(t.colors.row_hover, px(14.))
            .child(lead)
            .child(label)
    }

    fn initiative_chips(&mut self, r: &InitiativeRow, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let id = r.id;
        let (status, kind) = initiative_status(r.status);
        let owner = r.owner.map(|u| self.lookup.user_name(u));
        let status_chip = self
            .initiative_chip(
                "init-status",
                status_icon(kind, t.status_color(kind), 14.),
                status.into(),
                self.init_ui.menu == Some(InitMenu::Status(id)),
                cx,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.toggle_initiative_menu(InitMenu::Status(id), cx)
            }));
        let owner_chip = self
            .initiative_chip(
                "init-owner",
                match &owner {
                    Some(n) => avatar(n, false, 16.).into_any_element(),
                    None => {
                        icon("circle-user-round", 16., t.colors.text_quaternary).into_any_element()
                    }
                },
                owner
                    .clone()
                    .unwrap_or_else(|| i18n::t(i18n::MAC_INITIATIVES_NO_OWNER).into()),
                self.init_ui.menu == Some(InitMenu::Owner(id)),
                cx,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.toggle_initiative_menu(InitMenu::Owner(id), cx)
            }));
        let target_chip = self
            .initiative_chip(
                "init-target",
                icon("calendar", 14., t.colors.text_tertiary).into_any_element(),
                r.target
                    .map_or(i18n::t(i18n::MAC_INITIATIVES_TARGET_DATE).into(), fmt_day),
                false,
                cx,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open_initiative_dialog(Some(id), window, cx);
                let target = this.init_ui.target.clone();
                target.update(cx, |i, cx| i.focus(window, cx));
            }));
        let health = self
            .initiative_updates(id)
            .first()
            .map(|u| health_from_i64(u.health));
        let plan = self.initiative_plan_chips(r, cx);
        Self::initiative_block()
            .mt(px(20.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(status_chip)
                    .child(owner_chip)
                    .child(target_chip)
                    .children(plan)
                    .children(health.map(|h| health_pill(h, cx))),
            )
            .into_any_element()
    }

    /// Priority, labels and parent.
    fn initiative_plan_chips(
        &mut self,
        r: &InitiativeRow,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let t = theme(cx);
        let id = r.id;
        let l = self.lookup.clone();
        let labels: Vec<&LabelInfo> = r.labels.iter().filter_map(|i| l.labels.get(i)).collect();
        let (label_lead, label_text) = match labels.as_slice() {
            [] => (
                icon("tag", 14., t.colors.text_tertiary).into_any_element(),
                i18n::t(i18n::MAC_INITIATIVES_LABELS).to_string(),
            ),
            [one] => (label_dot(one.color), one.name.clone()),
            many => (
                label_dot(many[0].color),
                i18n::fill(i18n::t(i18n::MAC_INITIATIVES_N_LABELS), "n", many.len()),
            ),
        };
        let parent = r.parent.and_then(|p| self.initiative(p));
        let (parent_lead, parent_text) = match &parent {
            Some(p) => (
                self.initiative_glyph(p.color, 14.),
                i18n::fill(i18n::t(i18n::MAC_INITIATIVES_UNDER_NAMED), "name", &p.name),
            ),
            None => (
                icon("corner-down-right", 14., t.colors.text_tertiary).into_any_element(),
                i18n::t(i18n::MAC_INITIATIVES_PARENT_INITIATIVE).to_string(),
            ),
        };
        let priority = match r.priority {
            0 => i18n::t(i18n::MAC_INITIATIVES_PRIORITY).to_string(),
            n => crate::data::priority_label(n).to_string(),
        };
        let chips = [
            (
                "init-priority",
                priority_icon(r.priority, cx),
                priority,
                InitMenu::Priority(id),
            ),
            ("init-labels", label_lead, label_text, InitMenu::Labels(id)),
            (
                "init-parent",
                parent_lead,
                parent_text,
                InitMenu::Parent(id),
            ),
        ];
        chips
            .into_iter()
            .map(|(key, lead, text, menu)| {
                let open = self.init_ui.menu == Some(menu);
                self.initiative_chip(key, lead, text, open, cx)
                    .when(ui::probes_enabled(), |d| {
                        d.child(ui::probe(key.to_string()))
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.toggle_initiative_menu(menu, cx)
                    }))
                    .into_any_element()
            })
            .collect()
    }

    fn initiative_description(&mut self, r: &InitiativeRow, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let id = r.id;
        let empty = r.description.is_empty();
        Self::initiative_block()
            .mt(px(20.))
            .child(
                div()
                    .id("init-description")
                    .pressable(i18n::t(i18n::MAC_INITIATIVES_EDIT_DESCRIPTION))
                    .cursor_pointer()
                    .rounded(t.radii.md)
                    .hover_bg(t.colors.row_hover, t.radii.md)
                    .text_size(t.text.body)
                    .line_height(px(20.))
                    .text_color(if empty {
                        t.colors.text_quaternary
                    } else {
                        t.colors.text_secondary
                    })
                    .child(if empty {
                        i18n::t(i18n::MAC_INITIATIVES_ADD_ADESCRIPTION).to_string()
                    } else {
                        r.description.clone()
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_initiative_dialog(Some(id), window, cx);
                        let field = this.init_ui.description.clone();
                        field.update(cx, |i, cx| i.focus(window, cx));
                    })),
            )
            .into_any_element()
    }

    fn initiative_progress(&mut self, id: Uuid, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let s = self.initiative_scope(id);
        let projects = self.initiative_family_projects(id).len();
        let counts = if s.total == 0 {
            i18n::t(i18n::MAC_INITIATIVES_NO_ISSUES_IN_PROJECTS).to_string()
        } else {
            let text = i18n::t(if projects == 1 {
                i18n::MAC_INITIATIVES_DONE_ONE
            } else {
                i18n::MAC_INITIATIVES_DONE_MANY
            });
            let text = i18n::fill(text, "done", s.done);
            let text = i18n::fill(&text, "total", s.total);
            let text = i18n::fill(&text, "started", s.started);
            i18n::fill(&text, "n", projects)
        };
        Self::initiative_block()
            .child(Self::initiative_heading(
                i18n::t(i18n::MAC_INITIATIVES_PROGRESS),
                None,
                cx,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(progress_ring(
                        "initiative-ring",
                        s.frac(),
                        28.,
                        4.,
                        t.colors.accent,
                        t.colors.border_strong,
                    ))
                    .child(
                        div()
                            .w(px(48.))
                            .flex_none()
                            .text_size(px(15.))
                            .font_weight(FontWeight(600.))
                            .text_color(t.colors.text)
                            .child(format!("{}%", s.percent())),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child(counts),
                    ),
            )
            .into_any_element()
    }

    fn initiative_deleted_banner(&mut self, id: Uuid, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        div()
            .h(px(36.))
            .flex_none()
            .px(px(24.))
            .flex()
            .items_center()
            .gap(px(12.))
            .bg(t.colors.accent_soft)
            .text_size(t.text.small)
            .text_color(t.colors.text_secondary)
            .child(i18n::t(i18n::MAC_INITIATIVES_WAS_DELETED))
            .child(
                button(
                    "init-restore",
                    i18n::t(i18n::MAC_INITIATIVES_RESTORE),
                    BtnKind::Secondary,
                    false,
                    cx,
                )
                .relative()
                .when(ui::probes_enabled(), |d| {
                    d.child(ui::probe("init-restore".to_string()))
                })
                .on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.restore_initiative(id, cx)),
                ),
            )
            .into_any_element()
    }

    fn render_initiative_missing(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let back = empty_states::secondary(
            "init-back",
            i18n::t(i18n::MAC_INITIATIVES_ALL_INITIATIVES),
            cx,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
            this.set_view(View::Initiatives, window, cx)
        }))
        .into_any_element();
        empty_states::empty_block(
            empty_states::Art::Target,
            i18n::t(i18n::MAC_INITIATIVES_INITIATIVE_NOT_FOUND),
            Some(i18n::t(i18n::MAC_INITIATIVES_NOT_FOUND_HINT).into()),
            vec![back],
            true,
            cx,
        )
    }
    /// Beside the initiative's name in the location bar.
    pub(crate) fn render_initiative_lead(
        &mut self,
        id: Uuid,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if self.initiative(id).is_none() {
            return vec![];
        }
        vec![
            ui::icon_btn("init-more", "ellipsis", cx)
                .tooltip_with_shortcut(i18n::t(i18n::MAC_INITIATIVES_EDIT_COPY_DELETE), None)
                .child(ui::trigger_bounds("init-more"))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.toggle_initiative_menu(InitMenu::More(id), cx)
                }))
                .into_any_element(),
        ]
    }

    /// At the right end of the location bar.
    pub(crate) fn render_initiative_actions(
        &mut self,
        id: Uuid,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if self.initiative(id).is_none() {
            return vec![];
        }
        vec![
            ui::bare_button("init-updates", "bell", false, cx)
                .tooltip_with_shortcut(
                    i18n::t(i18n::MAC_INITIATIVES_POST_AN_INITIATIVE_UPDATE),
                    None,
                )
                .child(ui::trigger_bounds("init-updates"))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_initiative_update_dialog(id, window, cx)
                }))
                .into_any_element(),
            ui::bare_button("init-link", "link", false, cx)
                .tooltip_with_shortcut(
                    i18n::t(i18n::MAC_INITIATIVES_COPY_LINK),
                    crate::keymap::shortcut_for("tracklet::CopyLink"),
                )
                .child(ui::trigger_bounds("init-link"))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.copy_link(cx)))
                .into_any_element(),
        ]
    }
}
