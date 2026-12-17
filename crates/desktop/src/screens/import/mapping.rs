//! The mapping stage: which column feeds which property, the target team, the label option and
//! the dry run.
//!
//! Owns: `Tracklet::{render_import_mapping, render_import_team}`.
//! Depends on: `app::actions::import`, `ui::nav_menu`.
use super::*;
use crate::data::{ImportField, Plan};
use crate::i18n;
use gpui::SharedString;
use ui::{BtnKind, button, popover_shell};

impl Tracklet {
    /// "Into: Engineering" with its dropdown of teams.
    pub(super) fn render_import_team(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(state) = &self.import else {
            return div().into_any_element();
        };
        let (team, open) = (state.team, state.menu == Some(ImportMenu::Team));
        let name = self
            .lookup
            .team(team)
            .map_or(i18n::t(i18n::MAC_IMPORT_TEAM).to_string(), |t| {
                t.name.clone()
            });
        let menu = open.then(|| {
            let teams: Vec<(Uuid, String)> = self
                .lookup
                .teams
                .iter()
                .map(|t| (t.id, t.name.clone()))
                .collect();
            let items = teams
                .into_iter()
                .enumerate()
                .map(|(i, (id, name))| {
                    self.import_menu_item(
                        ("import-team", i),
                        name.into(),
                        id == team,
                        cx,
                        move |this, cx| this.set_import_team(id, cx),
                    )
                })
                .collect();
            self.import_menu("import-team", items, cx)
        });
        let t = theme(cx);
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(t.text.body)
            .child(
                div()
                    .text_color(t.colors.text_tertiary)
                    .child(i18n::t(i18n::MAC_IMPORT_CREATE_THE_ISSUES_IN)),
            )
            .child(self.render_import_select(
                "import-team",
                name.into(),
                false,
                ImportMenu::Team,
                cx,
            ))
            .children(menu.flatten())
            .into_any_element()
    }

    /// A dropdown trigger opening `menu`.
    fn render_import_select(
        &self,
        key: impl Into<SharedString>,
        label: SharedString,
        muted: bool,
        menu: ImportMenu,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key: SharedString = key.into();
        let open = self.import.as_ref().is_some_and(|i| i.menu == Some(menu));
        ui::select_button(key.clone(), label, Some(168.), open, cx)
            .when(muted, |d| d.opacity(0.6))
            .child(ui::trigger_bounds(key.to_string()))
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe(key.to_string()))
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if let Some(i) = &mut this.import {
                    i.menu = (i.menu != Some(menu)).then_some(menu);
                }
                cx.notify();
            }))
            .into_any_element()
    }

    fn import_menu_item(
        &self,
        id: impl Into<gpui::ElementId>,
        label: SharedString,
        checked: bool,
        cx: &mut Context<Self>,
        run: impl Fn(&mut Tracklet, &mut Context<Tracklet>) + 'static,
    ) -> ui::NavItem {
        let tick = theme(cx).colors.text_secondary;
        let row = ui::menu_row(id, false, cx)
            .child(div().flex_1().child(label.clone()))
            .when(checked, |d| d.child(icon("check", 14., tick)));
        let run = shared::popover::dismiss_with(cx, move |this, _, cx| {
            if let Some(i) = &mut this.import {
                i.menu = None;
            }
            run(this, cx);
            cx.notify();
        });
        ui::NavItem::new(row, run).choice(checked).label(label)
    }

    fn import_menu(
        &self,
        trigger: &str,
        items: Vec<ui::NavItem>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let anchor = shared::popover::trigger(cx, trigger)?;
        let menu = ui::nav_menu(
            "import-menu",
            i18n::t(i18n::MAC_IMPORT_IMPORT_CHOICES),
            anchor,
            popover_shell(220., cx).gap(px(1.)),
        )
        .items(items)
        .align(ui::Align::Start)
        .priority(30)
        .page(trigger.to_string())
        .on_close(shared::popover::dismiss_with(cx, |this, window, cx| {
            if let Some(i) = &mut this.import {
                i.menu = None;
                window.focus(&i.focus, cx);
            }
            cx.notify();
        }));
        shared::popover::inline(menu.into_any_element())
    }

    /// One row per column: its name, a sample value and the property it feeds.
    fn render_import_columns(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let Some(state) = &self.import else {
            return div().into_any_element();
        };
        let open = state.menu;
        let ImportStage::Mapping(m) = &state.stage else {
            return div().into_any_element();
        };
        let columns: Vec<(String, String, Option<ImportField>)> = m
            .table
            .headers
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let sample = m
                    .table
                    .rows
                    .iter()
                    .take(50)
                    .filter_map(|r| r.get(i))
                    .map(|v| v.trim())
                    .find(|v| !v.is_empty());
                let sample: String = sample
                    .unwrap_or_default()
                    .chars()
                    .take(120)
                    .map(|c| if c.is_control() { ' ' } else { c })
                    .collect();
                (name.clone(), sample, m.columns.get(i).copied().flatten())
            })
            .collect();
        let mut rows = vec![];
        let mut menu = None;
        for (i, (name, sample, field)) in columns.into_iter().enumerate() {
            let key = format!("import-column-{i}");
            if open == Some(ImportMenu::Column(i)) {
                let ignore = std::iter::once(None);
                let choices = ignore.chain(ImportField::ALL.into_iter().map(Some));
                let items = choices
                    .enumerate()
                    .map(|(n, choice)| {
                        let label = choice
                            .map_or(i18n::t(i18n::MAC_IMPORT_DONT_IMPORT), ImportField::label);
                        self.import_menu_item(
                            ("import-field", n),
                            label.into(),
                            choice == field,
                            cx,
                            move |this, cx| this.set_import_column(i, choice, cx),
                        )
                    })
                    .collect();
                menu = self.import_menu(&key, items, cx);
            }
            let label = field.map_or(i18n::t(i18n::MAC_IMPORT_DONT_IMPORT), ImportField::label);
            let select = self.render_import_select(
                key,
                label.into(),
                field.is_none(),
                ImportMenu::Column(i),
                cx,
            );
            rows.push(
                div()
                    .h(px(36.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        ui::truncate_with_tooltip(("import-head", i), name, t.text.body)
                            .w(px(160.))
                            .flex_none()
                            .text_size(t.text.body)
                            .font_weight(FontWeight(500.)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child(sample),
                    )
                    .child(
                        div()
                            .w(px(180.))
                            .flex_none()
                            .flex()
                            .justify_end()
                            .child(select),
                    ),
            );
        }
        div()
            .child(
                div()
                    .id("import-columns")
                    .max_h(px(220.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .children(rows)
                    .with_scrollbar(),
            )
            .children(menu)
            .into_any_element()
    }

    /// A dropdown that just closed, fading out.
    pub(super) fn render_import_menu_exit(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        shared::popover::leaving_inline(
            self,
            cx,
            "import-menu",
            |t| t.import.as_ref().and_then(|i| i.menu),
            |t, v| {
                if let Some(i) = &mut t.import {
                    i.menu = v;
                }
            },
            |this, cx| match this.import.as_ref().map(|i| &i.stage) {
                Some(ImportStage::Pick { .. }) => drop(this.render_import_team(cx)),
                Some(ImportStage::Mapping(_)) => drop(this.render_import_mapping(cx)),
                _ => {}
            },
        )
    }

    /// The mapping stage.
    pub(super) fn render_import_mapping(&mut self, cx: &mut Context<Self>) -> Div {
        let team = self.render_import_team(cx);
        let columns = self.render_import_columns(cx);
        let t = theme(cx);
        let Some(state) = &self.import else {
            return div();
        };
        let create = state.create_labels;
        let ImportStage::Mapping(m) = &state.stage else {
            return div();
        };
        let titled = m.columns.contains(&Some(ImportField::Title));
        let rows = m.table.rows.len();
        let heading = i18n::fill(
            i18n::t(if rows == 1 {
                i18n::MAC_IMPORT_HEADING_ONE_ROW
            } else {
                i18n::MAC_IMPORT_HEADING_ROWS
            }),
            "file",
            &m.file,
        );
        let heading = i18n::fill(&heading, "count", rows);
        let lossy = m.lossy;
        let plan = m.plan.clone();
        let ready = plan.as_ref().filter(|_| titled).map(|p| p.issues.len());
        let go = match ready {
            Some(n) => i18n::fill(
                i18n::t(if n == 1 {
                    i18n::MAC_IMPORT_IMPORT_ONE
                } else {
                    i18n::MAC_IMPORT_IMPORT_MANY
                }),
                "count",
                n,
            ),
            None if titled => i18n::t(i18n::MAC_IMPORT_CHECKING).to_string(),
            None => i18n::t(i18n::MAC_IMPORT_IMPORT).to_string(),
        };
        let blocked = ready.is_none_or(|n| n == 0);
        let labels = ui::check_box("import-labels", create, cx)
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe("import-labels".to_string()))
            })
            .accessibility_label(i18n::t(i18n::MAC_IMPORT_CREATE_MISSING_LABELS))
            .on_change(ui::changed(cx, |this: &mut Self, _, _, cx| {
                this.toggle_import_labels(cx)
            }));
        let summary = match &plan {
            _ if !titled => {
                vec![note_line(
                    i18n::t(i18n::MAC_IMPORT_CHOOSE_THE_COLUMN_THAT_HOLDS_THE).to_string(),
                    t.colors.warn,
                )]
            }
            Some(p) => summary_lines(p, &t),
            None => vec![note_line(
                i18n::t(i18n::MAC_IMPORT_CHECKING_ROWS).into(),
                t.colors.text_tertiary,
            )],
        };
        div()
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(t.text.body)
                            .font_weight(FontWeight(500.))
                            .child(heading),
                    )
                    .child(div().flex_none().child(team)),
            )
            .children(lossy.then(|| {
                note_line(
                    i18n::t(i18n::MAC_IMPORT_SOME_CHARACTERS_COULD_NOT_BE_READ).into(),
                    t.colors.warn,
                )
            }))
            .child(
                div()
                    .border_t_1()
                    .border_b_1()
                    .border_color(t.colors.border_subtle)
                    .py(px(4.))
                    .child(columns),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(t.text.body)
                    .child(labels)
                    .child(i18n::t(i18n::MAC_IMPORT_CREATE_MISSING_LABELS)),
            )
            .child(
                div()
                    .id("import-summary")
                    .max_h(px(104.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .children(summary)
                    .with_scrollbar(),
            )
            .child(
                footer()
                    .child(
                        button(
                            "import-again",
                            i18n::t(i18n::MAC_IMPORT_CHOOSE_ANOTHER_FILE),
                            BtnKind::Ghost,
                            false,
                            cx,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, window, cx| {
                                this.focus_import(window, cx);
                                this.restart_import(cx)
                            },
                        )),
                    )
                    .child(div().flex_1())
                    .child(
                        button("import-run", go, BtnKind::Primary, blocked, cx).on_click(
                            cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.focus_import(window, cx);
                                this.run_import(cx)
                            }),
                        ),
                    ),
            )
    }
}

/// One line of the summary.
pub(super) fn note_line(text: String, color: gpui::Hsla) -> AnyElement {
    div()
        .flex_none()
        .text_size(px(12.))
        .line_height(px(18.))
        .text_color(color)
        .child(text)
        .into_any_element()
}

/// What the dry run says: how much is created, then everything that is not as written.
fn summary_lines(p: &Plan, t: &ui::Theme) -> Vec<AnyElement> {
    let n = p.issues.len();
    let mut head = i18n::fill(
        i18n::t(if n == 1 {
            i18n::MAC_IMPORT_WILL_CREATE_ONE
        } else {
            i18n::MAC_IMPORT_WILL_CREATE_MANY
        }),
        "count",
        n,
    );
    if !p.new_labels.is_empty() {
        let mut names = p
            .new_labels
            .iter()
            .take(4)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        if p.new_labels.len() > 4 {
            names.push_str(", \u{2026}");
        }
        let n = p.new_labels.len();
        head.push_str(&i18n::fill(
            &i18n::fill(
                i18n::t(if n == 1 {
                    i18n::MAC_IMPORT_AND_ONE_LABEL
                } else {
                    i18n::MAC_IMPORT_AND_LABELS
                }),
                "count",
                n,
            ),
            "names",
            names,
        ));
    }
    let mut lines = vec![note_line(head, t.colors.text)];
    if !p.skipped.is_empty() {
        let mut rows = p
            .skipped
            .iter()
            .take(6)
            .map(|s| s.0.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        if p.skipped.len() > 6 {
            rows.push_str(", \u{2026}");
        }
        let n = p.skipped.len();
        let text = i18n::fill(
            &i18n::fill(
                i18n::t(if n == 1 {
                    i18n::MAC_IMPORT_ONE_SKIPPED
                } else {
                    i18n::MAC_IMPORT_MANY_SKIPPED
                }),
                "count",
                n,
            ),
            "rows",
            rows,
        );
        lines.push(note_line(text, t.colors.warn));
    }
    lines.extend(
        p.notes
            .iter()
            .map(|n| note_line(report::note_text(n), t.colors.text_tertiary)),
    );
    lines
}
