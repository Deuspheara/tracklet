//! Cycles screen (every team or one): current / upcoming / past sections and the row context menu (`ui::nav_menu`).
//! Owns: `render_cycles`, `render_cycle_menu`, public surface of the cycles module.
//! Entry points: `Tracklet::render_cycles`.
//! Depends on: `projects` (dates, `Dlg`), siblings for rows, chart, dialog, detail.
mod actions;
mod add_issues;
mod automation;
mod cycle_detail;
mod cycle_dialog;
mod job;
mod rows;
mod scope_chart;
mod sections;
mod state;

gpui::actions!(
    section,
    [
        /// Fold or unfold the section heading that has the keyboard.
        Toggle
    ]
);

use super::projects::{Dlg, iso_day, parse_day};
use super::*;
use crate::i18n;
use model::Entity as _;
use protocol::Op;
pub(crate) use state::{CRow, CycleStatus};
use std::collections::HashMap;
use web_time::Instant;

impl Tracklet {
    // ------------------------------------------------------------------ screen
    /// Cycles screen: current, upcoming and past sections.
    pub(crate) fn render_cycles(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let rows = self.cycle_rows();
        let teams = self.lookup.teams.clone();
        let sel = self.view.team();
        let rows: Vec<CRow> = rows
            .into_iter()
            .filter(|r| sel.is_none_or(|t| t == r.team))
            .collect();
        let mut tabs = ui::tab_row(cx).child(
            tab_button(
                "cyc-all",
                i18n::t(i18n::MAC_CYCLES_ALL_TEAMS),
                sel.is_none(),
                cx,
            )
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe("cyc-all".to_string()))
            })
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.set_view(View::Cycles, window, cx)
            })),
        );
        if teams.len() > 1 {
            for (i, tm) in teams.iter().enumerate() {
                let tid = tm.id;
                tabs = tabs.child(
                    tab_button(("cyc-team", i), tm.key.clone(), sel == Some(tid), cx)
                        .when(ui::probes_enabled(), |d| {
                            d.child(ui::probe(format!("cyc-tab-{tid}")))
                        })
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.set_view(View::TeamCycles(tid), window, cx)
                        })),
                );
            }
        }
        let top = self.render_view_bar(Some(tabs.into_any_element()), vec![], cx);
        let body = if rows.is_empty() {
            let add = empty_states::cta(
                "empty-new-cycle",
                i18n::t(i18n::MAC_CYCLES_CREATE_ACYCLE),
                None,
                cx,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.open_cycle_dialog(None, window, cx)
            }))
            .into_any_element();
            empty_states::empty_block(
                empty_states::Art::Cycle,
                i18n::t(i18n::MAC_CYCLES_NO_CYCLES),
                Some(i18n::t(i18n::MAC_CYCLES_CYCLES_HINT).into()),
                vec![add],
                false,
                cx,
            )
        } else {
            let mut out: Vec<AnyElement> = vec![];
            for (key, label, st) in [
                (
                    "current",
                    i18n::t(i18n::MAC_CYCLES_CURRENT),
                    CycleStatus::Current,
                ),
                (
                    "upcoming",
                    i18n::t(i18n::MAC_CYCLES_UPCOMING),
                    CycleStatus::Upcoming,
                ),
                ("past", i18n::t(i18n::MAC_CYCLES_PAST), CycleStatus::Past),
            ] {
                let mut group: Vec<&CRow> = rows.iter().filter(|r| r.status == st).collect();
                if group.is_empty() {
                    continue;
                }
                group.sort_by_key(|r| {
                    (
                        st == CycleStatus::Past,
                        if st == CycleStatus::Past {
                            -r.starts
                        } else {
                            r.starts
                        },
                    )
                });
                let closed = self.proj.collapsed.contains(key);
                let header = div()
                    .id(key)
                    .h(px(38.))
                    .flex_none()
                    .px(px(24.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .relative()
                    .child(
                        ui::row_band(cx)
                            .bg(t.colors.group_header)
                            .child(ui::ring_around(t.radii.md, cx)),
                    )
                    .tab_stop_marked()
                    // Its own keys: the list around it would take Enter and Space.
                    .key_context("SectionHeading")
                    .on_action(cx.listener(move |this, _: &Toggle, _, cx| {
                        this.toggle_cycle_section(key, cx)
                    }))
                    .text_size(t.text.small)
                    .font_weight(FontWeight(500.))
                    .text_color(t.colors.text)
                    .cursor_pointer()
                    .child(ui::disclosure_caret(
                        gpui::SharedString::from(format!("cyc-caret-{key}")),
                        !closed,
                        12.,
                        t.colors.text_tertiary,
                    ))
                    .child(label)
                    .child(
                        div()
                            .font_weight(FontWeight(400.))
                            .text_color(t.colors.text_tertiary)
                            .child(group.len().to_string()),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.toggle_cycle_section(key, cx)
                    }));
                out.push(ui::disclosure_semantics(header, label, !closed).into_any_element());
                let hint = group.len() as f32 * 44.;
                let mut section: Vec<AnyElement> = vec![];
                for (i, r) in group.into_iter().enumerate() {
                    section.push(self.render_cycle_row(i, r, teams.len() > 1, cx));
                    if st == CycleStatus::Current {
                        section.push(self.render_cycle_chart(r, cx));
                    }
                }
                out.push(
                    ui::motion::collapse(
                        gpui::SharedString::from(format!("cyc-section-{key}")),
                        !closed,
                        hint,
                        div()
                            .w_full()
                            .flex_none()
                            .flex()
                            .flex_col()
                            .children(section),
                    )
                    .into_any_element(),
                );
            }
            div()
                .id("cycles-list")
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .overflow_y_scroll()
                .children(out)
                .with_scrollbar()
                .into_any_element()
        };
        div()
            .id("cycles")
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(top)
            .child(ui::motion::swap(
                "cycle-team",
                sel,
                ui::motion::Enter::soft(),
                div().flex_1().min_h_0().flex().flex_col().child(body),
            ))
            .children(self.render_cycle_menu(cx))
            .into_any_element()
    }

    fn render_cycle_menu(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let live = self.proj.cycle_menu.map(Some);
        shared::presence::remember("cycle-menu", live.as_ref());
        if live.is_some() {
            return self.render_cycle_menu_live(cx);
        }
        self.render_ghost(
            "cycle-menu",
            ui::motion::EXIT_FAST,
            cx,
            |this, m: Option<Uuid>| this.proj.cycle_menu = m,
            |this| this.proj.cycle_menu.take(),
            |this, cx| this.render_cycle_menu_live(cx),
        )
    }

    fn render_cycle_menu_live(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let cid = self.proj.cycle_menu?;
        let t = theme(cx);
        let incomplete = self.cycle_incomplete(cid).len();
        let starred = self.nav.favorites.contains(FavKind::Cycle, cid);
        let edit = menu_row("cm-edit", false, cx)
            .child(icon("settings", 14., t.colors.text_tertiary))
            .child(i18n::t(i18n::MAC_CYCLES_EDIT_CYCLE));
        let edit = ui::NavItem::new(
            edit,
            shared::popover::dismiss_with(cx, move |this, window, cx| {
                this.open_cycle_dialog(Some(cid), window, cx)
            }),
        );
        let fav_label = if starred {
            i18n::t(i18n::MAC_CYCLES_REMOVE_FROM_FAVORITES)
        } else {
            i18n::t(i18n::MAC_CYCLES_ADD_TO_FAVORITES)
        };
        let fav = menu_row("cm-favorite", false, cx)
            .child(icon(
                "star",
                14.,
                if starred {
                    t.colors.warn
                } else {
                    t.colors.text_tertiary
                },
            ))
            .child(fav_label);
        let fav = ui::NavItem::new(
            fav,
            shared::popover::dismiss_with(cx, move |this, _, cx| {
                this.proj.cycle_menu = None;
                this.toggle_favorite(FavKind::Cycle, cid, cx);
            }),
        );
        let roll = menu_row("cm-roll", false, cx)
            .child(icon("arrow-right", 14., t.colors.text_tertiary))
            .child(i18n::t(i18n::MAC_CYCLES_ROLL_MENU));
        let roll = ui::NavItem::new(
            roll,
            shared::popover::dismiss_with(cx, move |this, _, cx| {
                this.proj.cycle_menu = None;
                this.proj.dlg = Some(Dlg::Rollover(cid));
                cx.notify();
            }),
        )
        .disabled(incomplete == 0);
        // Only what has ended is put away.
        let finished = self
            .lookup
            .cycles
            .iter()
            .any(|c| c.id == cid && c.ends < today() && c.archived_at.is_none());
        let archive = menu_row("cm-archive", false, cx)
            .when(ui::probes_enabled(), |d| {
                d.relative().child(ui::probe("menu:cm-archive".to_string()))
            })
            .child(icon("archive", 14., t.colors.text_tertiary))
            .child(i18n::t(i18n::MAC_CYCLES_ARCHIVE_CYCLE));
        let archive = ui::NavItem::new(
            archive,
            shared::popover::dismiss_with(cx, move |this, _, cx| {
                this.proj.cycle_menu = None;
                this.archive_cycle(cid, cx);
            }),
        )
        .disabled(!finished);
        let anchor = shared::popover::trigger(cx, &format!("cycle-more-{cid}"))?;
        Some(
            ui::nav_menu(
                "cycle-menu",
                i18n::t(i18n::MAC_CYCLES_CYCLE_ACTIONS),
                anchor,
                popover_shell(220., cx),
            )
            .item(edit.label(i18n::t(i18n::MAC_CYCLES_EDIT_CYCLE)))
            .item(fav.label(fav_label))
            .item(roll.label(i18n::t(i18n::MAC_CYCLES_ROLL_MENU)))
            .item(archive.label(i18n::t(i18n::MAC_CYCLES_ARCHIVE_CYCLE)))
            .align(ui::Align::End)
            .exit(shared::popover::exit_dur())
            .on_close(shared::popover::dismiss_with(cx, |this, _, cx| {
                this.proj.cycle_menu = None;
                cx.notify();
            }))
            .into_any_element(),
        )
    }
    /// The list's actions in the location bar: the cadence of the team showing, and a new cycle.
    pub(crate) fn render_cycles_actions(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let rule_team = self
            .view
            .team()
            .or_else(|| self.lookup.teams.first().map(|t| t.id));
        let mut out = vec![];
        if let Some(tid) = rule_team {
            out.push(
                ui::bare_text_button(
                    "cycle-automation",
                    i18n::t(i18n::MAC_CYCLES_AUTOMATION),
                    Some("refresh-cw"),
                    cx,
                )
                .tooltip_with_shortcut(i18n::t(i18n::MAC_CYCLES_AUTOMATION_TIP), None)
                .child(ui::trigger_bounds("cycle-automation"))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.open_cycle_rule_dialog(tid, cx)
                }))
                .into_any_element(),
            );
        }
        out.push(
            ui::bare_text_button(
                "new-cycle",
                i18n::t(i18n::MAC_CYCLES_NEW_CYCLE),
                Some("plus"),
                cx,
            )
            .child(ui::trigger_bounds("new-cycle"))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.open_cycle_dialog(None, window, cx)
            }))
            .into_any_element(),
        );
        out
    }
}
