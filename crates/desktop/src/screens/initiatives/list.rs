//! The initiatives list: status tabs, the initiatives grouped by status with their owner,
//! target date, latest health and rolled-up progress, and the empty states.
//!
//! Owns: `render_initiatives`. One row is `parts::row`.
//! Entry points: `Tracklet::render_initiatives` (`View::Initiatives`).
//! Depends on: `arrange` (what shows, under which headings), `actions` (cursor, tabs, dialog),
//! `parts::menus` (row context menu).
use super::arrange::{InitHeading, InitSection};
use super::parts::RowPlace;
use super::*;
use crate::data::initiative_status;
use crate::i18n;
use crate::screens::projects::label_dot;

impl Tracklet {
    /// The page: header tabs, then the grouped rows.
    pub(crate) fn render_initiatives(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let tab = self.init_ui.tab;
        let filtered = self.initiatives_filtered();
        let tabs: Vec<AnyElement> = InitTab::ALL
            .into_iter()
            .map(|to| {
                tab_button(to.key(), to.label(), tab == to, cx)
                    .when(ui::probes_enabled(), |d| {
                        d.child(ui::probe(to.key().to_string()))
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.set_initiative_tab(to, cx)
                    }))
                    .into_any_element()
            })
            .collect();
        let tabs = ui::tab_row(cx).children(tabs).into_any_element();
        let controls = vec![
            ui::bar_button("init-filter", "list-filter", filtered, cx)
                .tooltip_with_shortcut(i18n::t(i18n::MAC_INITIATIVES_FILTER), None)
                .child(ui::trigger_bounds("init-filter"))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.toggle_initiative_menu(InitMenu::Filter, cx)
                }))
                .into_any_element(),
            ui::bar_button("init-display", "sliders-horizontal", false, cx)
                .tooltip_with_shortcut(i18n::t(i18n::MAC_INITIATIVES_DISPLAY), None)
                .child(ui::trigger_bounds("init-display"))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.toggle_initiative_menu(InitMenu::Display, cx)
                }))
                .into_any_element(),
        ];
        let top = self.render_view_bar(Some(tabs), controls, cx);
        let sections = self.arranged_initiatives();
        let body = if sections.is_empty() {
            self.render_initiatives_empty(cx)
        } else {
            self.render_initiative_groups(sections, cx)
        };
        div()
            .id("initiatives")
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(top)
            .child(ui::motion::swap(
                "initiative-tab",
                tab as u8,
                ui::motion::Enter::rise(),
                div().flex_1().min_h_0().flex().flex_col().child(body),
            ))
            .children(self.render_initiative_menu(cx))
            .into_any_element()
    }

    fn render_initiative_groups(
        &mut self,
        sections: Vec<InitSection>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let names: Vec<(Uuid, String)> = self
            .initiative_rows()
            .into_iter()
            .map(|r| (r.id, r.name))
            .collect();
        let mut shown: std::collections::HashMap<Uuid, usize> = Default::default();
        let mut out: Vec<AnyElement> = vec![];
        let mut cursor_item = None;
        for (heading, group) in sections {
            if heading != InitHeading::All {
                out.push(self.initiative_group_heading(heading, group.len(), cx));
            }
            for (depth, r) in group {
                let repeat = shown.entry(r.id).or_insert(0);
                // An outlined row sits under its parent; any other says which one it has.
                let parent = r
                    .parent
                    .filter(|_| depth == 0)
                    .and_then(|p| names.iter().find(|n| n.0 == p))
                    .map(|n| n.1.clone());
                let place = RowPlace {
                    depth,
                    repeat: *repeat,
                    parent,
                };
                *repeat += 1;
                if self.init_ui.cursor == Some(r.id) && cursor_item.is_none() {
                    cursor_item = Some(out.len());
                }
                out.push(self.render_initiative_list_row(&r, place, cx));
            }
        }
        if let Some(at) = cursor_item.filter(|_| std::mem::take(&mut self.init_ui.reveal)) {
            self.init_ui.scroll.scroll_to_item(at);
        }
        div()
            .id("initiatives-list")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .track_scroll(&self.init_ui.scroll)
            .children(out)
            .with_scrollbar_for(&self.init_ui.scroll)
            .into_any_element()
    }

    fn initiative_group_heading(
        &mut self,
        heading: InitHeading,
        count: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let (lead, name) = match heading {
            InitHeading::Status(status) => {
                let (name, kind) = initiative_status(status);
                let lead = status_icon(kind, t.status_color(kind), 14.).into_any_element();
                (Some(lead), name.to_string())
            }
            InitHeading::Priority(p) => (Some(priority_icon(p, cx)), priority_name(p).to_string()),
            InitHeading::Label(label) => match label.and_then(|l| self.lookup.labels.get(&l)) {
                Some(l) => (Some(label_dot(l.color)), l.name.clone()),
                None => (None, i18n::t(i18n::MAC_INITIATIVES_NO_LABEL).to_string()),
            },
            InitHeading::All => (None, String::new()),
        };
        div()
            .h(px(38.))
            .flex_none()
            .px(px(24.))
            .flex()
            .items_center()
            .gap(px(8.))
            .relative()
            .child(ui::row_band(cx).bg(t.colors.group_header))
            .text_size(t.text.small)
            .font_weight(FontWeight(500.))
            .text_color(t.colors.text)
            .children(lead)
            .child(name)
            .child(
                div()
                    .font_weight(FontWeight(400.))
                    .text_color(t.colors.text_tertiary)
                    .child(count.to_string()),
            )
            .into_any_element()
    }

    fn render_initiatives_empty(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if self.initiatives_filtered() {
            return self.render_initiatives_filtered_out(cx);
        }
        let add = empty_states::cta(
            "empty-new-initiative",
            i18n::t(i18n::MAC_INITIATIVES_NEW_INITIATIVE),
            None,
            cx,
        )
        .when(ui::probes_enabled(), |d| {
            d.child(ui::probe("empty-new-initiative".to_string()))
        })
        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
            this.open_initiative_dialog(None, window, cx)
        }))
        .into_any_element();
        let (title, body) = match self.init_ui.tab {
            InitTab::All => (
                i18n::t(i18n::MAC_INITIATIVES_NO_INITIATIVES_YET),
                i18n::t(i18n::MAC_INITIATIVES_HINT),
            ),
            InitTab::Active => (
                i18n::t(i18n::MAC_INITIATIVES_NO_ACTIVE_INITIATIVES),
                i18n::t(i18n::MAC_INITIATIVES_ACTIVE_HINT),
            ),
            InitTab::Planned => (
                i18n::t(i18n::MAC_INITIATIVES_NO_PLANNED_INITIATIVES),
                i18n::t(i18n::MAC_INITIATIVES_PLANNED_HINT),
            ),
            InitTab::Completed => (
                i18n::t(i18n::MAC_INITIATIVES_NO_COMPLETED_INITIATIVES),
                i18n::t(i18n::MAC_INITIATIVES_COMPLETED_HINT),
            ),
        };
        empty_states::empty_block(
            empty_states::Art::Target,
            title,
            Some(body.into()),
            vec![add],
            self.init_ui.tab == InitTab::All,
            cx,
        )
    }

    fn render_initiatives_filtered_out(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let clear = empty_states::cta(
            "init-clear-filter",
            i18n::t(i18n::MAC_INITIATIVES_CLEAR_FILTER),
            None,
            cx,
        )
        .when(ui::probes_enabled(), |d| {
            d.child(ui::probe("init-clear-filter".to_string()))
        })
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.clear_initiative_filter(cx)))
        .into_any_element();
        empty_states::empty_block(
            empty_states::Art::Target,
            i18n::t(i18n::MAC_INITIATIVES_NO_MATCH),
            None,
            vec![clear],
            false,
            cx,
        )
    }
    /// The list's actions in the location bar.
    pub(crate) fn render_initiatives_actions(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![
            ui::bare_button("init-list-link", "link", false, cx)
                .tooltip_with_shortcut(
                    i18n::t(i18n::MAC_INITIATIVES_COPY_LINK),
                    crate::keymap::shortcut_for("tracklet::CopyLink"),
                )
                .child(ui::trigger_bounds("init-list-link"))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.copy_link(cx)))
                .into_any_element(),
            ui::bare_text_button(
                "new-initiative",
                i18n::t(i18n::MAC_INITIATIVES_NEW_INITIATIVE),
                Some("plus"),
                cx,
            )
            .child(ui::trigger_bounds("new-initiative"))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.open_initiative_dialog(None, window, cx)
            }))
            .into_any_element(),
        ]
    }
}
