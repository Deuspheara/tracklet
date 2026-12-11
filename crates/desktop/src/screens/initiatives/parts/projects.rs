//! The projects of an initiative page: heading with "Add projects", one row per project (health,
//! lead, target, progress, status) with a remove button, and the empty state.
//!
//! Owns: `initiative_project_section`.
//! States of a row: rest, cursor (keyboard or pointer); the remove button keeps its slot and
//! shows on the row under the pointer or the cursor.
//! Depends on: `screens::projects` rows (`PRow`).
use super::super::*;
use crate::i18n;
use crate::screens::projects::{PRow, pstatus};
use gpui::{MouseMoveEvent, SharedString};

impl Tracklet {
    /// The blocks of the section, and which of them holds the cursor.
    pub(in super::super) fn initiative_project_section(
        &mut self,
        initiative: Uuid,
        cx: &mut Context<Self>,
    ) -> (Vec<AnyElement>, Option<usize>) {
        let ids = self.initiative_project_ids(initiative);
        let mut rows = self.project_rows_in(false);
        rows.retain(|r| ids.contains(&r.id));
        rows.sort_by_cached_key(|r| ids.iter().position(|i| *i == r.id));
        let add = self
            .phdr_btn(
                "init-add-projects",
                i18n::t(i18n::MAC_INITIATIVES_ADD_PROJECTS),
                Some("plus"),
                false,
                cx,
            )
            .relative()
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe("init-add-projects".to_string()))
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.toggle_initiative_menu(InitMenu::Projects(initiative), cx)
            }))
            .into_any_element();
        let mut out = vec![
            Self::initiative_block()
                .child(Self::initiative_heading(
                    i18n::t(i18n::MAC_INITIATIVES_PROJECTS),
                    Some(add),
                    cx,
                ))
                .into_any_element(),
        ];
        if rows.is_empty() {
            out.push(self.initiative_no_projects(initiative, cx));
        }
        let mut cursor = None;
        for r in &rows {
            if self.init_ui.cursor == Some(r.id) {
                cursor = Some(out.len());
            }
            out.push(self.initiative_project_row(initiative, r, cx));
        }
        (out, cursor)
    }

    fn initiative_no_projects(&mut self, initiative: Uuid, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let add = empty_states::secondary(
            "init-empty-add",
            i18n::t(i18n::MAC_INITIATIVES_ADD_PROJECTS),
            cx,
        )
        .relative()
        .when(ui::probes_enabled(), |d| {
            d.child(ui::probe("init-empty-add".to_string()))
        })
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.toggle_initiative_menu(InitMenu::Projects(initiative), cx)
        }));
        Self::initiative_block()
            .child(
                div()
                    .p(px(16.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .rounded(t.radii.lg)
                    .border_1()
                    .border_dashed()
                    .border_color(t.colors.border_strong)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child(i18n::t(i18n::MAC_INITIATIVES_PROJECTS_HINT)),
                    )
                    .child(add),
            )
            .into_any_element()
    }

    fn initiative_project_row(
        &mut self,
        initiative: Uuid,
        r: &PRow,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let pid = r.id;
        let on = self.init_ui.cursor == Some(pid);
        let group: SharedString = format!("init-project-{pid}").into();
        let remove = format!("init-remove-{pid}");
        let (status, kind) = pstatus(r.state);
        let percent = (r.frac() * 100.).round() as i64;
        let row = div()
            .id(group.clone())
            .pressable_selected(r.name.clone(), on)
            .group(group.clone())
            .relative()
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe(group.to_string()))
            })
            .h(px(44.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(12.))
            .rounded(t.radii.md)
            .cursor_pointer()
            .when(on, |d| d.bg(t.colors.row_hover))
            .on_mouse_move(cx.listener(move |this, _: &MouseMoveEvent, _, cx| {
                this.hover_initiative_row(pid, cx)
            }))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open_project(pid, window, cx)
            }))
            .child(self.project_glyph(r.icon, r.color, 16.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(t.text.body)
                    .font_weight(FontWeight(500.))
                    .text_color(t.colors.text)
                    .child(r.name.clone()),
            )
            .children(r.health.map(|h| health_pill(h, cx)))
            .child(div().w(px(20.)).flex_none().child(match &r.lead {
                Some((_, n)) => avatar(n, false, 20.).into_any_element(),
                None => icon("circle-user-round", 20., t.colors.text_quaternary).into_any_element(),
            }))
            .child(
                div()
                    .w(px(48.))
                    .flex_none()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_meta)
                    .child(r.target.map(fmt_day).unwrap_or_default()),
            )
            .child(
                div()
                    .w(px(88.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(progress_bar(
                        "initiative-project-progress",
                        r.frac(),
                        40.,
                        4.,
                        cx,
                    ))
                    .child(
                        div()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_secondary)
                            .child(format!("{percent}%")),
                    ),
            )
            .child(
                div()
                    .w(px(92.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(t.text.small)
                    .text_color(t.colors.text_secondary)
                    .child(status_icon(kind, t.status_color(kind), 14.))
                    .child(status),
            )
            .child(
                div()
                    .id(SharedString::from(remove.clone()))
                    .pressable(i18n::t(i18n::MAC_INITIATIVES_REMOVE_FROM_INITIATIVE))
                    .relative()
                    .when(ui::probes_enabled(), |d| d.child(ui::probe(remove)))
                    .size(px(24.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .when(!on, |d| d.opacity(0.).group_hover(group, |s| s.opacity(1.)))
                    .hover_bg(t.colors.control_active, t.radii.pill)
                    .tooltip_with_shortcut(
                        i18n::t(i18n::MAC_INITIATIVES_REMOVE_FROM_INITIATIVE),
                        Some("⌘⌫"),
                    )
                    .child(icon("x", 14., t.colors.text_tertiary))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.remove_initiative_project(initiative, pid, cx)
                    })),
            );
        // The row's own hover fill sits inside the column's side padding.
        Self::initiative_block()
            .px(px(16.))
            .child(row)
            .into_any_element()
    }
}
