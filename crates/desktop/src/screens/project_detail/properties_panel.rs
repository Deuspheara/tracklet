//! Project properties side panel (status, priority, lead, dates, labels, dependencies).
//! Owns: `render_project_properties`.
//! Depends on: `projects::PRow`.
use super::projects::PdMenu;
use super::*;
use crate::i18n;
use crate::screens::shared::layout_probe::{lq_block, lq_container};
use gpui::SharedString;

/// Width of the column of property names.
const NAME_W: f32 = 80.;

impl Tracklet {
    /// Properties side panel (`stacked`: full-width block under the content of a narrow window).
    pub(super) fn render_project_properties(
        &mut self,
        p: &PRow,
        stacked: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let id = p.id;
        let (sname, skind) = pstatus(p.state);
        let l = self.lookup.clone();
        // members = distinct assignees; teams of the project's issues
        let ids = self.project_issue_ids(id);
        let (members, teams): (Vec<Uuid>, Vec<Uuid>) = self.sync.read(|c| {
            let (mut m, mut tm) = (vec![], vec![]);
            for i in &ids {
                if let Some(r) = c.pool.get(ModelKind::Issue, *i) {
                    if let Some(a) = r.id_field("assignee_id")
                        && !m.contains(&a)
                    {
                        m.push(a);
                    }
                    if let Some(x) = r.id_field("team_id")
                        && !tm.contains(&x)
                    {
                        tm.push(x);
                    }
                }
            }
            (m, tm)
        });
        let dependency_rows = self.project_dependency_rows(p, cx);
        let priority_row = self.project_menu_row(
            "pd-rail-priority",
            match p.priority {
                0 => i18n::t(i18n::MAC_PROJECTS_NO_PRIORITY),
                n => crate::data::priority_label(n),
            },
            p.priority == 0,
            priority_icon(p.priority, cx),
            PdMenu::Priority,
            cx,
        );
        let chips: Vec<AnyElement> = p
            .labels
            .iter()
            .filter_map(|x| l.labels.get(x))
            .map(|x| chip_lg(x.name.clone(), x.color, Some(90.), cx).into_any_element())
            .collect();
        let none = if chips.is_empty() {
            i18n::t(i18n::MAC_PROJECTS_NO_LABELS)
        } else {
            i18n::t(i18n::MAC_PROJECTS_LABELS)
        };
        let chips = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .min_w_0()
            .children(chips)
            .into_any_element();
        let labels_row = self.project_menu_row(
            "pd-rail-labels",
            none,
            p.labels.iter().all(|x| !l.labels.contains_key(x)),
            chips,
            PdMenu::Labels,
            cx,
        );
        let initiative_rows = self.project_initiative_rows(id, cx);
        let row = |label: &'static str, said: &'static str, v: AnyElement| {
            div()
                .id(label)
                .pressable(said)
                .children(lq_block("pd-rail", label))
                .min_h(px(32.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded_full()
                .text_size(t.text.body)
                .text_color(t.colors.text)
                .cursor_pointer()
                .hover_bg(t.colors.card_hover, t.radii.pill)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_project_dialog(Some(id), window, cx)
                }))
                .child(v)
        };
        let group = |label: &'static str| {
            div()
                .px(px(8.))
                .pt(px(4.))
                .pb(px(4.))
                .text_size(t.text.small)
                .font_weight(FontWeight(500.))
                .text_color(t.colors.text_tertiary)
                .child(label)
        };
        // A property's name, beside its value or values.
        let line = |label: &'static str, values: Vec<AnyElement>| {
            div()
                .flex()
                .items_start()
                .child(
                    div()
                        .w(px(NAME_W))
                        .flex_none()
                        .h(px(32.))
                        .px(px(8.))
                        .flex()
                        .items_center()
                        .text_size(t.text.small)
                        .text_color(t.colors.text_tertiary)
                        .child(label),
                )
                .child(div().flex_1().min_w_0().flex().flex_col().children(values))
        };
        let flex = |ch: Vec<AnyElement>| {
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.))
                .min_w_0()
                .children(ch)
                .into_any_element()
        };
        let team_names: Vec<String> = teams
            .iter()
            .filter_map(|x| l.team(*x).map(|t| t.name.clone()))
            .collect();
        // Made before the rail is put together, which borrows the context for its rows.
        let (properties, progress) = (ui::rail_card(cx), ui::rail_card(cx));
        div()
            .id("pd-rail")
            .children(lq_container("pd-rail"))
            .when(!stacked, |d| {
                d.w(px(self.nav.rail_w))
                    .flex_none()
                    .h_full()
                    .overflow_y_scroll()
                    .px(px(metrics::INSET))
                    .pb(px(metrics::INSET))
            })
            .when(stacked, |d| d.w_full().flex_none().mt(px(24.)))
            .flex()
            .flex_col()
            .gap(px(metrics::INSET))
            .child(
                properties
                    .child(group(i18n::t(i18n::MAC_PROJECTS_PROPERTIES)))
                    .child(line(
                        i18n::t(i18n::MAC_PROJECTS_STATUS),
                        vec![
                            row(
                                "Status",
                                i18n::t(i18n::MAC_PROJECTS_STATUS),
                                flex(vec![
                                    status_icon(skind, t.status_color(skind), 14.),
                                    div().child(sname).into_any_element(),
                                ]),
                            )
                            .into_any_element(),
                        ],
                    ))
                    .child(line(
                        i18n::t(i18n::MAC_PROJECTS_PRIORITY),
                        vec![priority_row],
                    ))
                    .child(line(
                        i18n::t(i18n::MAC_PROJECTS_LEAD),
                        vec![
                            row(
                                "Lead",
                                i18n::t(i18n::MAC_PROJECTS_LEAD),
                                match &p.lead {
                                    Some((_, n)) => flex(vec![
                                        avatar(n, false, 16.).into_any_element(),
                                        div().child(n.clone()).into_any_element(),
                                    ]),
                                    None => div()
                                        .text_color(t.colors.text_tertiary)
                                        .child(i18n::t(i18n::MAC_PROJECTS_NO_LEAD))
                                        .into_any_element(),
                                },
                            )
                            .into_any_element(),
                        ],
                    ))
                    .child(line(
                        i18n::t(i18n::MAC_PROJECTS_MEMBERS),
                        vec![
                            row(
                                "Members",
                                i18n::t(i18n::MAC_PROJECTS_MEMBERS),
                                if members.is_empty() {
                                    div()
                                        .text_color(t.colors.text_tertiary)
                                        .child(i18n::t(i18n::MAC_PROJECTS_NO_MEMBERS))
                                        .into_any_element()
                                } else {
                                    flex(
                                        members
                                            .iter()
                                            .take(4)
                                            .map(|m| {
                                                avatar(&l.user_name(*m), false, 18.)
                                                    .into_any_element()
                                            })
                                            .collect(),
                                    )
                                },
                            )
                            .into_any_element(),
                        ],
                    ))
                    .child(line(
                        i18n::t(i18n::MAC_PROJECTS_DATES),
                        vec![
                            row(
                                "Start",
                                i18n::t(i18n::MAC_PROJECTS_START),
                                div()
                                    .text_color(if p.start.is_some() {
                                        t.colors.text
                                    } else {
                                        t.colors.text_tertiary
                                    })
                                    .child(p.start.map_or(
                                        i18n::t(i18n::MAC_PROJECTS_NO_START_DATE).into(),
                                        fmt_day,
                                    ))
                                    .into_any_element(),
                            )
                            .into_any_element(),
                            row(
                                "Target",
                                i18n::t(i18n::MAC_PROJECTS_TARGET),
                                div()
                                    .text_color(if p.target.is_some() {
                                        t.colors.text
                                    } else {
                                        t.colors.text_tertiary
                                    })
                                    .child(p.target.map_or(
                                        i18n::t(i18n::MAC_PROJECTS_NO_TARGET_DATE).into(),
                                        fmt_day,
                                    ))
                                    .into_any_element(),
                            )
                            .into_any_element(),
                        ],
                    ))
                    .child(line(
                        i18n::t(i18n::MAC_PROJECTS_INITIATIVE),
                        initiative_rows,
                    ))
                    .child(line(
                        i18n::t(i18n::MAC_PROJECTS_TEAMS),
                        vec![
                            row(
                                "Teams",
                                i18n::t(i18n::MAC_PROJECTS_TEAMS),
                                div()
                                    .text_color(t.colors.text)
                                    .child(if team_names.is_empty() {
                                        i18n::t(i18n::MAC_PROJECTS_NO_TEAM).into()
                                    } else {
                                        team_names.join(", ")
                                    })
                                    .into_any_element(),
                            )
                            .into_any_element(),
                        ],
                    ))
                    .child(line(i18n::t(i18n::MAC_PROJECTS_LABELS), vec![labels_row]))
                    .children(
                        (!dependency_rows.is_empty())
                            .then(|| line(i18n::t(i18n::MAC_PROJECTS_DEPENDS), dependency_rows)),
                    ),
            )
            .child(
                progress
                    .child(group(i18n::t(i18n::MAC_PROJECTS_PROGRESS)))
                    .child(
                        div()
                            .px(px(8.))
                            .py(px(6.))
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(10.))
                            .text_size(t.text.small)
                            .text_color(t.colors.text_secondary)
                            .child(progress_ring(
                                "project-ring",
                                p.frac(),
                                28.,
                                3.,
                                t.colors.accent,
                                t.colors.border_strong,
                            ))
                            .child(i18n::fill(
                                &i18n::fill(
                                    &i18n::fill(
                                        i18n::t(i18n::MAC_PROJECTS_ISSUES_DONE),
                                        "percent",
                                        (p.frac() * 100.).round() as i64,
                                    ),
                                    "done",
                                    p.done,
                                ),
                                "total",
                                p.total,
                            ))
                            .when_some(p.health, |d, h| d.child(health_pill(h, cx))),
                    ),
            )
            .with_scrollbar()
            .into_any_element()
    }

    /// A rail row that opens one of the overview's menus. Without anything to show beside it,
    /// `text` is the row's own words.
    fn project_menu_row(
        &self,
        key: &'static str,
        text: &'static str,
        empty: bool,
        value: AnyElement,
        menu: PdMenu,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);

        let worded = empty || menu == PdMenu::Priority;
        div()
            .id(key)
            .pressable(text)
            .min_h(px(32.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded_full()
            .text_size(t.text.body)
            .text_color(if empty {
                t.colors.text_tertiary
            } else {
                t.colors.text
            })
            .cursor_pointer()
            .hover_bg(t.colors.card_hover, t.radii.pill)
            .when(!empty, |d| d.child(value))
            .when(worded, |d| d.child(text))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.proj.tab = DetailTab::Overview;
                this.proj.pd_menu = Some(menu);
                cx.notify();
            }))
            .into_any_element()
    }

    /// "Blocked by …" and "Blocks …" rows; each opens the other project.
    fn project_dependency_rows(&mut self, p: &PRow, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = theme(cx);
        let l = self.lookup.clone();
        let blocked_by = p.blockers.iter().map(|id| (*id, true));
        let blocks = p.blocking.iter().map(|id| (*id, false));
        let mut out = vec![];
        for (i, (other, waits)) in blocked_by.chain(blocks).enumerate() {
            let Some(info) = l.projects.iter().find(|x| x.id == other) else {
                continue;
            };
            let broken = if waits {
                self.dependency_violated(other, p.id)
            } else {
                self.dependency_violated(p.id, other)
            };
            let verb = i18n::t(if waits {
                i18n::MAC_PROJECTS_BLOCKED_BY
            } else {
                i18n::MAC_PROJECTS_BLOCKS
            });
            let text = format!("{verb} {}", info.name);
            let color = if broken {
                t.colors.danger
            } else {
                t.colors.text_tertiary
            };
            out.push(
                div()
                    .id(("pd-rail-dependency", i))
                    .pressable(if broken {
                        i18n::fill(i18n::t(i18n::MAC_PROJECTS_STARTS_TOO_EARLY), "text", &text)
                    } else {
                        text.clone()
                    })
                    .min_h(px(32.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded_full()
                    .text_size(t.text.body)
                    .text_color(t.colors.text)
                    .cursor_pointer()
                    .hover_bg(t.colors.card_hover, t.radii.pill)
                    .child(icon(
                        if waits {
                            "triangle-alert"
                        } else {
                            "arrow-right"
                        },
                        14.,
                        color,
                    ))
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(text),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_project(other, window, cx)
                    }))
                    .into_any_element(),
            );
        }
        out
    }

    /// One rail row per initiative of the project (it opens it), else one that chooses.
    fn project_initiative_rows(&mut self, id: Uuid, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = theme(cx);
        let row = |key: SharedString, name: String| {
            div()
                .id(key.clone())
                .pressable(name)
                .relative()
                .when(ui::probes_enabled(), |d| {
                    d.child(ui::probe(key.to_string()))
                })
                .min_h(px(32.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded_full()
                .text_size(t.text.body)
                .cursor_pointer()
                .hover_bg(t.colors.card_hover, t.radii.pill)
        };
        let mine = self.project_initiatives(id);
        if mine.is_empty() {
            let choose = row(
                "pd-rail-no-initiative".into(),
                i18n::t(i18n::MAC_PROJECTS_NO_INITIATIVE).into(),
            )
            .text_color(t.colors.text_tertiary)
            .child(i18n::t(i18n::MAC_PROJECTS_NO_INITIATIVE))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.proj.tab = DetailTab::Overview;
                this.proj.pd_menu = Some(PdMenu::Initiatives);
                cx.notify();
            }));
            return vec![choose.into_any_element()];
        }
        mine.into_iter()
            .map(|i| {
                let iid = i.id;
                row(format!("pd-rail-initiative-{iid}").into(), i.name.clone())
                    .text_color(t.colors.text)
                    .child(icon("target", 14., i.color))
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(i.name),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_initiative(iid, window, cx)
                    }))
                    .into_any_element()
            })
            .collect()
    }
}
