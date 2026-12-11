//! What the agent found or did, shown as the app shows it elsewhere: a list of issues, one
//! issue, projects, or names. An issue and a project open on a click.
//!
//! Owns: `render_agent_card`. Probes: `agent-issue-<identifier>`, `agent-project-<name>`,
//! `agent-more-<n>`.
//! Depends on: `results`.
use super::super::results::{Card, Issue, Project, state_kind};
use super::super::*;
use super::conversation::Counters;
use crate::i18n;
use gpui::{Div, Pixels, SharedString, Stateful};

/// Issues shown before asking for the rest.
const FIRST: usize = 6;
/// Names shown at most.
const NAMES: usize = 20;
/// The page is wide enough for a project beside an issue's title from this window width.
const ROOMY: f32 = 1100.;

fn frame(cx: &App) -> Div {
    let t = theme(cx);
    div()
        .w_full()
        .flex()
        .flex_col()
        .rounded(t.radii.lg)
        .border_1()
        .border_color(t.colors.border_panel)
        .bg(t.colors.card)
        .overflow_hidden()
}

fn chip(label: String, glyph: Option<&'static str>, cx: &App) -> Div {
    let t = theme(cx);
    div()
        .flex_none()
        .max_w(px(180.))
        .h(px(22.))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(5.))
        .rounded_full()
        .bg(t.colors.control_active)
        .text_size(t.text.small)
        .text_color(t.colors.text_secondary)
        .children(glyph.map(|g| icon(g, 12., t.colors.text_tertiary)))
        .child(div().min_w_0().truncate().child(label))
}

impl Tracklet {
    pub(super) fn render_agent_card(
        &mut self,
        key: BlockKey,
        card: &Card,
        counters: &mut Counters,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let n = Counters::next(&mut counters.cards);
        match card {
            Card::Issues { issues, total } => self.render_agent_issues(key, n, issues, *total, cx),
            Card::Issue(issue) => self.render_agent_issue(n, issue, cx),
            Card::Projects(projects) => self.render_agent_projects(n, projects, cx),
            Card::Names(names) => {
                let t = theme(cx);
                let rest = names.len().saturating_sub(NAMES);
                div()
                    .w_full()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .children(
                        names
                            .iter()
                            .take(NAMES)
                            .map(|name| chip(name.clone(), None, cx)),
                    )
                    .when(rest > 0, |d| {
                        d.child(
                            div()
                                .text_size(t.text.small)
                                .text_color(t.colors.text_tertiary)
                                .child(i18n::fill(
                                    i18n::t(i18n::MAC_AGENT_AND_MORE),
                                    "count",
                                    rest,
                                )),
                        )
                    })
                    .into_any_element()
            }
        }
    }

    /// A clickable part of a card that opens the issue `identifier`.
    fn agent_issue_link(
        &self,
        id: SharedString,
        issue: &Issue,
        radius: Pixels,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let t = theme(cx);
        let identifier = issue.identifier.clone();
        let probe =
            ui::probes_enabled().then(|| ui::probe(format!("agent-issue-{}", issue.identifier)));
        div()
            .id(id)
            .pressable(format!("{} {}", issue.identifier, issue.title))
            .cursor_pointer()
            // First: its fill lies under what the caller adds.
            .hover_bg(t.colors.card_hover, radius)
            .tab_stop_ring(cx)
            .children(probe)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open_agent_issue(&identifier, window, cx)
            }))
    }

    fn render_agent_issues(
        &mut self,
        key: BlockKey,
        n: usize,
        issues: &[Issue],
        total: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        if issues.is_empty() {
            return frame(cx)
                .px(px(14.))
                .py(px(9.))
                .text_color(t.colors.text_tertiary)
                .child(i18n::t(i18n::MAC_AGENT_NO_MATCH))
                .into_any_element();
        }
        let all = self.agent.all_rows.contains(&key);
        let shown = if all {
            issues.len()
        } else {
            issues.len().min(FIRST)
        };
        let roomy = self.nav.win_w >= ROOMY;
        let mut list = frame(cx);
        for (i, issue) in issues.iter().take(shown).enumerate() {
            let kind = state_kind(issue);
            let row = self
                .agent_issue_link(format!("agent-card-{n}-{i}").into(), issue, px(0.), cx)
                .h(px(36.))
                .flex_none()
                .px(px(12.))
                .flex()
                .items_center()
                .gap(px(10.))
                .when(i > 0, |d| {
                    d.border_t_1().border_color(t.colors.border_subtle)
                })
                .children(issue.priority.map(|p| priority_icon(p, cx)))
                .child(
                    div()
                        .flex_none()
                        .min_w(px(56.))
                        .text_size(t.text.small)
                        .text_color(t.colors.text_meta)
                        .font_features(ui::tabular_digits())
                        .child(issue.identifier.clone()),
                )
                .child(status_icon(kind, t.status_color(kind), 14.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(t.colors.text)
                        .child(issue.title.clone()),
                )
                .children(
                    issue
                        .project
                        .clone()
                        .filter(|_| roomy)
                        .map(|p| chip(p, Some("box"), cx)),
                )
                .children(issue.assignee.as_deref().map(|a| avatar(a, false, 18.)));
            list = list.child(row);
        }
        let rest = issues.len() - shown;
        if rest > 0 || total > issues.len() as i64 {
            let more = (rest > 0).then(|| {
                button(
                    SharedString::from(format!("agent-more-{n}")),
                    i18n::fill(i18n::t(i18n::MAC_AGENT_SHOW_MORE), "count", rest),
                    BtnKind::Ghost,
                    false,
                    cx,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.agent.all_rows.insert(key);
                    cx.notify();
                }))
            });
            list = list.child(
                div()
                    .h(px(38.))
                    .flex_none()
                    .pl(px(14.))
                    .pr(px(6.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_t_1()
                    .border_color(t.colors.border_subtle)
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .child(i18n::fill(
                        &i18n::fill(i18n::t(i18n::MAC_AGENT_SHOWN_OF), "shown", shown),
                        "total",
                        total,
                    ))
                    .children(more),
            );
        }
        list.into_any_element()
    }

    fn render_agent_issue(
        &mut self,
        n: usize,
        issue: &Issue,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let kind = state_kind(issue);
        let facts: Vec<&str> = [&issue.state, &issue.assignee, &issue.project]
            .into_iter()
            .filter_map(|f| f.as_deref())
            .collect();
        let head = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(t.text.small)
            .text_color(t.colors.text_tertiary)
            .child(status_icon(kind, t.status_color(kind), 14.))
            .child(
                div()
                    .flex_none()
                    .font_features(ui::tabular_digits())
                    .child(issue.identifier.clone()),
            )
            .when(!facts.is_empty(), |d| {
                d.child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(format!("\u{b7} {}", facts.join(" \u{b7} "))),
                )
            });
        let inside = self
            .agent_issue_link(format!("agent-card-{n}").into(), issue, t.radii.lg, cx)
            .w_full()
            .px(px(14.))
            .py(px(12.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .rounded(t.radii.lg)
            .child(head)
            .child(
                div()
                    .font_weight(FontWeight(500.))
                    .text_color(t.colors.text)
                    .child(issue.title.clone()),
            )
            .children(issue.description.clone().map(|d| {
                div()
                    .text_size(t.text.small)
                    .line_height(px(18.))
                    .text_color(t.colors.text_tertiary)
                    .line_clamp(2)
                    .child(d)
            }))
            .when(!issue.labels.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.))
                        .children(issue.labels.iter().map(|l| chip(l.clone(), None, cx))),
                )
            });
        frame(cx).child(inside).into_any_element()
    }

    fn render_agent_projects(
        &mut self,
        n: usize,
        projects: &[Project],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let mut list = frame(cx);
        for (i, project) in projects.iter().enumerate() {
            let name = project.name.clone();
            let probe =
                ui::probes_enabled().then(|| ui::probe(format!("agent-project-{}", project.name)));
            let status = project.status.as_deref().map(project_status);
            let bar = (project.issues > 0).then(|| {
                let done = (project.done as f32 / project.issues as f32).clamp(0., 1.);
                div()
                    .flex_none()
                    .w(px(64.))
                    .h(px(4.))
                    .rounded_full()
                    .bg(t.colors.control_active)
                    .child(
                        div()
                            .h_full()
                            .w(gpui::relative(done))
                            .rounded_full()
                            .bg(t.colors.accent),
                    )
            });
            let said = match project.issues {
                0 => name.clone(),
                all => i18n::fill(
                    &i18n::fill(
                        &i18n::fill(i18n::t(i18n::MAC_AGENT_PROJECT_DONE), "name", &name),
                        "done",
                        project.done,
                    ),
                    "all",
                    all,
                ),
            };
            list = list.child(
                div()
                    .id(SharedString::from(format!("agent-card-{n}-{i}")))
                    .pressable(said)
                    .h(px(36.))
                    .flex_none()
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .cursor_pointer()
                    .when(i > 0, |d| {
                        d.border_t_1().border_color(t.colors.border_subtle)
                    })
                    .hover_bg(t.colors.card_hover, px(0.))
                    .tab_stop_ring(cx)
                    .children(probe)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_agent_project(&name, window, cx)
                    }))
                    .child(icon("box", 14., t.colors.text_tertiary))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(t.colors.text)
                            .child(project.name.clone()),
                    )
                    .children(status.map(|s| {
                        div()
                            .flex_none()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child(s)
                    }))
                    .children(bar),
            );
        }
        list.into_any_element()
    }
}

/// A project's status as the server stores it, in the reader's language.
fn project_status(status: &str) -> String {
    let said = match status {
        "backlog" => i18n::t(i18n::MAC_AGENT_PROJECT_BACKLOG),
        "planned" => i18n::t(i18n::MAC_AGENT_PROJECT_PLANNED),
        "in_progress" => i18n::t(i18n::MAC_AGENT_PROJECT_IN_PROGRESS),
        "started" => i18n::t(i18n::MAC_AGENT_PROJECT_STARTED),
        "completed" => i18n::t(i18n::MAC_AGENT_PROJECT_COMPLETED),
        "canceled" => i18n::t(i18n::MAC_AGENT_PROJECT_CANCELED),
        other => return other.replace('_', " "),
    };
    said.into()
}
