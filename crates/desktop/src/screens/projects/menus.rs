//! The popovers of the projects header: timeline zoom, display (mode, grouping, order) and
//! filter (status, priority, label, dependencies, archived).
//! Owns: `Tracklet::render_projects_menu`.
//! Depends on: `state`, `arrange`.
use super::*;
use crate::i18n;

/// Add `value` to a filter set, or take it out.
fn flip<T: Ord + Copy>(set: &mut BTreeSet<T>, value: T) {
    if !set.remove(&value) {
        set.insert(value);
    }
}

impl Tracklet {
    pub(super) fn render_projects_menu(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let live = self.proj.menu.map(Some);
        shared::presence::remember("projects-menu", live.as_ref());
        if live.is_some() {
            return self.render_projects_menu_live(cx);
        }
        self.render_ghost(
            "projects-menu",
            ui::motion::EXIT_FAST,
            cx,
            |this, m: Option<ProjMenu>| this.proj.menu = m,
            |this| this.proj.menu.take(),
            |this, cx| this.render_projects_menu_live(cx),
        )
    }

    fn render_projects_menu_live(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.proj.menu?;
        let (key, align) = match menu {
            ProjMenu::Filter => ("proj-filter", ui::Align::End),
            ProjMenu::Zoom => ("proj-zoom", ui::Align::End),
            ProjMenu::Display => ("proj-display", ui::Align::End),
        };
        let anchor = shared::popover::trigger(cx, key)?;
        let width = if menu == ProjMenu::Zoom { 172. } else { 220. };
        let name = match menu {
            ProjMenu::Zoom => i18n::t(i18n::MAC_PROJECTS_TIMELINE_ZOOM),
            ProjMenu::Display => i18n::t(i18n::MAC_PROJECTS_PROJECT_DISPLAY),
            ProjMenu::Filter => i18n::t(i18n::MAC_PROJECTS_PROJECT_FILTER),
        };
        let pop = ui::nav_menu("projects-menu", name, anchor, popover_shell(width, cx));
        let pop = match menu {
            ProjMenu::Zoom => self.zoom_items(pop, cx),
            ProjMenu::Display => self.display_items(pop, cx),
            ProjMenu::Filter => self.filter_items(pop, cx).max_height(px(620.)),
        };
        Some(
            pop.align(align)
                .page(format!("{menu:?}"))
                .exit(shared::popover::exit_dur())
                .on_close(shared::popover::dismiss_with(cx, |this, _, cx| {
                    this.proj.menu = None;
                    cx.notify();
                }))
                .into_any_element(),
        )
    }

    fn zoom_items(&mut self, mut pop: ui::NavMenu, cx: &mut Context<Self>) -> ui::NavMenu {
        let t = theme(cx);
        for z in [Zoom::Year, Zoom::Quarter, Zoom::Month, Zoom::Week] {
            let on = self.proj.zoom == z;
            let row = menu_row(z.label(), false, cx)
                .child(z.label())
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .when(on, |d| d.child(icon("check", 12., t.colors.text_secondary)))
                        .child(
                            div()
                                .text_size(t.text.micro)
                                .text_color(t.colors.text_tertiary)
                                .child(z.key()),
                        ),
                );
            let pick = shared::popover::dismiss_with(cx, move |this, _, cx| {
                this.proj.zoom = z;
                this.proj.pan = 0.;
                this.proj.menu = None;
                cx.notify();
            });
            let mut item = ui::NavItem::new(row, pick).choice(on).label(z.label());
            if let Some(k) = z.key().chars().next() {
                item = item.shortcut(k);
            }
            pop = pop.item(item);
        }
        pop
    }

    /// One choice of the display popover: it applies and closes.
    #[allow(clippy::too_many_arguments)]
    fn display_choice(
        &self,
        pop: ui::NavMenu,
        id: impl Into<gpui::ElementId>,
        label: &'static str,
        ic: Option<&'static str>,
        on: bool,
        apply: impl Fn(&mut ProjUi) + 'static,
        cx: &mut Context<Self>,
    ) -> ui::NavMenu {
        let t = theme(cx);
        let row = menu_row(id, false, cx)
            .child(label)
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .when(on, |d| d.child(icon("check", 12., t.colors.text_secondary)))
                    .children(ic.map(|ic| icon(ic, 14., t.colors.text_tertiary))),
            );
        let pick = shared::popover::dismiss_with(cx, move |this, _, cx| {
            apply(&mut this.proj);
            this.proj.menu = None;
            cx.notify();
        });
        pop.item(ui::NavItem::new(row, pick).choice(on).label(label))
    }

    fn display_items(&mut self, mut pop: ui::NavMenu, cx: &mut Context<Self>) -> ui::NavMenu {
        let (mode, group, order) = (self.proj.mode, self.proj.group_by, self.proj.order_by);
        for (m, label, ic) in [
            (ProjMode::List, i18n::t(i18n::MAC_PROJECTS_LIST), "list"),
            (
                ProjMode::Timeline,
                i18n::t(i18n::MAC_PROJECTS_TIMELINE),
                "chart-line",
            ),
        ] {
            let apply = move |p: &mut ProjUi| p.mode = m;
            pop = self.display_choice(pop, label, label, Some(ic), mode == m, apply, cx);
        }
        if mode == ProjMode::List {
            pop = pop.child(menu_heading(i18n::t(i18n::MAC_PROJECTS_GROUP_BY), cx));
            for (i, g) in ProjGroup::ALL.into_iter().enumerate() {
                let apply = move |p: &mut ProjUi| p.group_by = g;
                let id = ("pd-group", i);
                pop = self.display_choice(pop, id, g.label(), None, group == g, apply, cx);
            }
        }
        pop = pop.child(menu_heading(i18n::t(i18n::MAC_PROJECTS_ORDER), cx));
        for (i, o) in ProjOrder::ALL.into_iter().enumerate() {
            let apply = move |p: &mut ProjUi| p.order_by = o;
            let id = ("pd-order", i);
            pop = self.display_choice(pop, id, o.label(), None, order == o, apply, cx);
        }
        pop
    }

    /// One condition of the filter popover: it toggles and the popover stays.
    #[allow(clippy::too_many_arguments)]
    fn filter_choice(
        &self,
        pop: ui::NavMenu,
        id: impl Into<gpui::ElementId>,
        lead: AnyElement,
        label: String,
        on: bool,
        apply: impl Fn(&mut ProjUi) + 'static,
        cx: &mut Context<Self>,
    ) -> ui::NavMenu {
        let row = menu_row(id, false, cx)
            .child(lead)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(label.clone()),
            )
            .child(picker_checkbox(on, cx));
        let pick = shared::popover::dismiss_with(cx, move |this, _, cx| {
            apply(&mut this.proj);
            cx.notify();
        });
        pop.item(
            ui::NavItem::new(row, pick)
                .keep_open()
                .checked(on)
                .label(label),
        )
    }

    fn filter_items(&mut self, mut pop: ui::NavMenu, cx: &mut Context<Self>) -> ui::NavMenu {
        let t = theme(cx);
        let l = self.lookup.clone();
        for st in PSTATE_ORDER {
            let (name, kind) = pstatus(st);
            let on = self.proj.status_filter.contains(&st);
            let lead = status_icon(kind, t.status_color(kind), 14.);
            let apply = move |p: &mut ProjUi| flip(&mut p.status_filter, st);
            let id = ("pf", st as usize);
            pop = self.filter_choice(pop, id, lead, name.into(), on, apply, cx);
        }
        pop = pop.child(menu_heading(i18n::t(i18n::MAC_PROJECTS_PRIORITY), cx));
        for pr in [1, 2, 3, 4, 0] {
            let on = self.proj.priority_filter.contains(&pr);
            let lead = priority_icon(pr, cx);
            let name = priority_name(pr).to_string();
            let apply = move |p: &mut ProjUi| flip(&mut p.priority_filter, pr);
            let id = ("pf-priority", pr as usize);
            pop = self.filter_choice(pop, id, lead, name, on, apply, cx);
        }
        let labels = l.workspace_labels();
        if !labels.is_empty() {
            pop = pop.child(menu_heading(i18n::t(i18n::MAC_PROJECTS_LABELS), cx));
        }
        for (i, label) in labels.into_iter().enumerate() {
            let (lid, color) = (label.id, label.color);
            let on = self.proj.label_filter.contains(&lid);
            let apply = move |p: &mut ProjUi| flip(&mut p.label_filter, lid);
            let id = ("pf-label", i);
            let lead = label_dot(color);
            pop = self.filter_choice(pop, id, lead, label.name.clone(), on, apply, cx);
        }
        pop = pop.child(menu_heading(i18n::t(i18n::MAC_PROJECTS_DEPENDENCIES), cx));
        for (i, d) in DepFilter::ALL.into_iter().enumerate() {
            let on = self.proj.dep_filter.contains(&d);
            let color = if d == DepFilter::Violated {
                t.colors.danger
            } else {
                t.colors.text_tertiary
            };
            let lead = icon("triangle-alert", 14., color).into_any_element();
            let apply = move |p: &mut ProjUi| flip(&mut p.dep_filter, d);
            let id = ("pf-dep", i);
            pop = self.filter_choice(pop, id, lead, d.label().into(), on, apply, cx);
        }
        let on = self.proj.show_archived;
        let lead = icon("archive", 14., t.colors.text_tertiary).into_any_element();
        let apply = |p: &mut ProjUi| p.show_archived = !p.show_archived;
        let label = i18n::t(i18n::MAC_PROJECTS_SHOW_ARCHIVED).into();
        self.filter_choice(pop, "pf-archived", lead, label, on, apply, cx)
    }
}

/// A section heading inside a popover.
pub(crate) fn menu_heading(label: &'static str, cx: &gpui::App) -> Div {
    let t = theme(cx);
    div()
        .h(px(28.))
        .flex_none()
        .px(px(8.))
        .pt(px(6.))
        .flex()
        .items_center()
        .text_size(t.text.micro)
        .font_weight(FontWeight(500.))
        .text_color(t.colors.text_tertiary)
        .child(label)
}

/// The coloured dot that stands for a label.
pub(crate) fn label_dot(color: Hsla) -> AnyElement {
    div()
        .size(px(14.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(div().size(px(9.)).rounded_full().bg(color))
        .into_any_element()
}
