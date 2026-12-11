//! Properties rail of the issue detail (status, priority, assignee, labels, project, cycle, due date).
//!
//! Owns: `Tracklet::render_property_row`, `Tracklet::render_properties_panel`.
//! Entry points: `render_properties_panel`. A duplicate also shows a link to its original.
//! Depends on: `state::IssueFacts`, `app::PickerKind`.
use super::property_names::property_name;
use super::*;
use crate::i18n;
use crate::screens::shared::due::{due_label, due_tone};
use crate::screens::shared::layout_probe::{lq_block, lq_container};
use crate::screens::shared::status_time::status_time_tip;
use gpui::Div;

impl Tracklet {
    /// One row of the properties rail: the value alone, which names itself.
    pub(crate) fn render_property_row(
        &self,
        label: &'static str,
        value: AnyElement,
        kind: Option<PickerKind>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.property_row(label, value, kind, None, cx)
    }

    /// `status_of` is the issue whose time in each status the hover lists.
    fn property_row(
        &self,
        label: &'static str,
        value: AnyElement,
        kind: Option<PickerKind>,
        status_of: Option<Uuid>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let (tip_text, key) = match label {
            "Status" => (
                i18n::t(i18n::MAC_ISSUES_SET_STATUS),
                crate::keymap::shortcut_in("IssueDetail", "tracklet::PickStatus"),
            ),
            "Priority" => (
                i18n::t(i18n::MAC_ISSUES_SET_PRIORITY),
                crate::keymap::shortcut_in("IssueDetail", "tracklet::PickPriority"),
            ),
            "Assignee" => (
                i18n::t(i18n::MAC_ISSUES_ASSIGN),
                crate::keymap::shortcut_in("IssueDetail", "tracklet::PickAssignee"),
            ),
            "Delegate" => (i18n::t(i18n::MAC_ISSUES_DELEGATE_TO_AN_AGENT), None),
            "Labels" => (
                i18n::t(i18n::MAC_ISSUES_CHANGE_LABELS),
                crate::keymap::shortcut_in("IssueDetail", "tracklet::PickLabel"),
            ),
            "Project" => (i18n::t(i18n::MAC_ISSUES_SET_PROJECT), None),
            "Cycle" => (i18n::t(i18n::MAC_ISSUES_SET_CYCLE), None),
            "Milestone" => (i18n::t(i18n::MAC_ISSUES_SET_MILESTONE), None),
            "Estimate" => (
                i18n::t(i18n::MAC_ISSUES_SET_ESTIMATE),
                crate::keymap::shortcut_in("IssueDetail", "issue::PickEstimate"),
            ),
            "Parent" => (i18n::t(i18n::MAC_ISSUES_SET_PARENT_ISSUE), None),
            "Team" => (i18n::t(i18n::MAC_ISSUES_MOVE_TO_TEAM), None),
            _ => (
                i18n::t(i18n::MAC_ISSUES_SET_DUE_DATE),
                crate::keymap::shortcut_in("IssueDetail", "issue::PickDue"),
            ),
        };
        let probe = match label {
            "Status" => "prop-status",
            "Priority" => "prop-priority",
            "Assignee" => "prop-assignee",
            "Delegate" => "prop-delegate",
            "Labels" => "prop-labels",
            "Project" => "prop-project",
            "Cycle" => "prop-cycle",
            "Milestone" => "prop-milestone",
            "Estimate" => "prop-estimate",
            "Parent" => "prop-parent",
            "Team" => "prop-team",
            _ => "prop-due",
        };
        let mut btn = div()
            .id(label)
            .pressable(property_name(label))
            .relative()
            .min_h(px(32.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded_full()
            .text_size(t.text.body)
            .font_weight(FontWeight(400.))
            .text_color(t.colors.text)
            .map(|d| match status_of {
                Some(issue) => d
                    .tooltip_show_delay(ui::motion::tooltip_delay())
                    .tooltip(status_time_tip(cx.weak_entity(), issue, tip_text, key)),
                None => d.tooltip_with_shortcut(tip_text, key),
            })
            .child(value)
            .children(lq_block("issue-rail", probe))
            .child(ui::anchor_probe(probe));
        if let Some(k) = kind {
            btn = btn
                .tab_stop_ring_rounded(t.radii.pill, cx)
                .cursor_pointer()
                .hover_bg(t.colors.row_hover, t.radii.pill)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_picker(k.clone(), window, cx)
                }));
        }
        div().flex().flex_col().child(btn).into_any_element()
    }

    /// The issue `id` is marked as a duplicate of: `(id, identifier, title)`.
    fn original_of(&self, id: Uuid, l: &Lookup) -> Option<(Uuid, String, String)> {
        let (_, _, other) = self
            .relations_of(id)
            .into_iter()
            .find(|r| r.1 == RelKind::Duplicate)?;
        self.sync.read(|c| {
            let r = c.pool.get(ModelKind::Issue, other)?;
            Some((other, l.identifier(r), r.str("title").to_string()))
        })
    }

    /// "Duplicate of ENG-2 Title", which opens the original.
    fn render_original_row(
        &self,
        (other, ident, title): (Uuid, String, String),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        div()
            .flex()
            .flex_col()
            .mt(px(4.))
            .child(
                div()
                    .h(px(24.))
                    .px(px(8.))
                    .mb(px(4.))
                    .flex()
                    .items_center()
                    .text_size(t.text.small)
                    .font_weight(FontWeight(500.))
                    .text_color(t.colors.text_tertiary)
                    .child(i18n::t(i18n::MAC_ISSUES_DUPLICATE_OF)),
            )
            .child(ui::observed(
                div()
                    .id("prop-original")
                    .pressable(i18n::fill(
                        &i18n::fill(
                            i18n::t(i18n::MAC_ISSUES_DUPLICATE_OF_ISSUE),
                            "ident",
                            &ident,
                        ),
                        "title",
                        &title,
                    ))
                    .min_h(px(32.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded_full()
                    .text_size(t.text.body)
                    .text_color(t.colors.text)
                    .tab_stop_ring_rounded(t.radii.pill, cx)
                    .cursor_pointer()
                    .hover_bg(t.colors.row_hover, t.radii.pill)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_detail(other, window, cx)
                    }))
                    .child(icon("copy", 14., t.colors.text_tertiary))
                    .child(
                        div()
                            .flex_none()
                            .text_color(t.colors.text_secondary)
                            .child(ident),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(title),
                    ),
            ))
            .into_any_element()
    }

    /// Right-hand properties rail with copy actions.
    pub(crate) fn render_properties_panel(&self, f: &IssueFacts, cx: &mut Context<Self>) -> Div {
        let t = theme(cx);
        let l = &f.l;
        let issue = &f.issue;
        let st = f.st.clone();
        let assignee = f.assignee.clone();
        let delegate = f.delegate.clone();
        let labels = f.labels.clone();
        let project = f.project.clone();
        let cycle = f.cycle.clone();
        let none = |s: &str| {
            div()
                .text_color(t.colors.text_tertiary)
                .font_weight(FontWeight(400.))
                .child(s.to_string())
                .into_any_element()
        };
        let val = |lead: AnyElement, text: String| {
            div()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(lead)
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(text),
                )
                .into_any_element()
        };
        let due = issue.get("due_date").and_then(Value::as_int);
        let today = today();
        let mut rail_rows = div()
            .flex()
            .flex_col()
            .child(self.property_row(
                "Status",
                st.map_or(none("—"), |s| {
                    val(
                        status_pop(("detail", issue.id), s.kind, s.color, 14.),
                        s.name,
                    )
                }),
                Some(PickerKind::Status),
                Some(issue.id),
                cx,
            ))
            .children(
                issue
                    .id_field("team_id")
                    .and_then(|id| l.team(id))
                    .map(|team| {
                        self.render_property_row(
                            "Team",
                            val(
                                crate::screens::shared::team_badge::team_badge(team, 14., cx),
                                team.name.clone(),
                            ),
                            Some(PickerKind::Team),
                            cx,
                        )
                    }),
            )
            .child(self.render_property_row(
                "Priority",
                val(
                    priority_pop(("detail", issue.id), issue.int("priority"), cx),
                    priority_label(issue.int("priority")).to_string(),
                ),
                Some(PickerKind::Priority),
                cx,
            ))
            .child(
                self.render_property_row(
                    "Assignee",
                    assignee.map_or(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_color(t.colors.text_tertiary)
                            .child(icon("circle-user-round", 14., t.colors.text_quaternary))
                            .child(i18n::t(i18n::MAC_ISSUES_ASSIGN))
                            .into_any_element(),
                        |u| val(avatar(&u.name, u.is_agent, 16.).into_any_element(), u.name),
                    ),
                    Some(PickerKind::Assignee),
                    cx,
                ),
            );
        if let Some(original) = self.original_of(issue.id, l) {
            rail_rows = rail_rows.child(self.render_original_row(original, cx));
        }
        if let Some(u) = delegate {
            rail_rows = rail_rows.child(
                self.render_property_row(
                    "Delegate",
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(avatar(&u.name, true, 16.))
                        .child(u.name)
                        .child(badge("agent", cx))
                        .into_any_element(),
                    Some(PickerKind::Delegate),
                    cx,
                ),
            );
        }
        let estimate = issue.get("estimate").and_then(Value::as_int);
        let scale = self.estimate_scale(issue.id_field("team_id"));
        let rail_rows = rail_rows
            .child(
                self.render_property_row(
                    "Estimate",
                    estimate.map_or(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_color(t.colors.text_tertiary)
                            .child(icon("target", 14., t.colors.text_quaternary))
                            .child(i18n::t(i18n::MAC_ISSUES_SET_ESTIMATE))
                            .into_any_element(),
                        |e| {
                            val(
                                icon("target", 14., t.colors.text_secondary).into_any_element(),
                                scale.long(e),
                            )
                        },
                    ),
                    Some(PickerKind::Estimate),
                    cx,
                ),
            )
            .child(
                self.render_property_row(
                    "Due Date",
                    due.map_or(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_color(t.colors.text_tertiary)
                            .child(icon("calendar", 14., t.colors.text_quaternary))
                            .child(i18n::t(i18n::MAC_ISSUES_SET_DUE_DATE))
                            .into_any_element(),
                        |d| {
                            let color = due_tone(d, today).color(&t);
                            val(
                                icon("calendar", 14., color).into_any_element(),
                                due_label(d, today),
                            )
                        },
                    ),
                    Some(PickerKind::Due),
                    cx,
                ),
            )
            .child(
                self.render_property_row(
                    "Cycle",
                    cycle.map_or(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_color(t.colors.text_tertiary)
                            .child(icon("refresh-cw", 14., t.colors.text_quaternary))
                            .child(i18n::t(i18n::MAC_ISSUES_ADD_TO_CYCLE))
                            .into_any_element(),
                        |c| {
                            val(
                                icon("refresh-cw", 14., t.colors.text_secondary).into_any_element(),
                                c.name,
                            )
                        },
                    ),
                    Some(PickerKind::Cycle),
                    cx,
                ),
            )
            .child(
                self.render_property_row(
                    "Parent",
                    f.parent.clone().map_or(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_color(t.colors.text_tertiary)
                            .child(icon("corner-down-right", 14., t.colors.text_quaternary))
                            .child(i18n::t(i18n::MAC_ISSUES_SET_PARENT))
                            .into_any_element(),
                        |(_, ident, title)| {
                            val(
                                icon("corner-down-right", 14., t.colors.text_secondary)
                                    .into_any_element(),
                                format!("{ident} {title}"),
                            )
                        },
                    ),
                    Some(PickerKind::Parent),
                    cx,
                ),
            );
        let label_rows = div().flex().flex_col().child(self.render_property_row(
            "Labels",
            if labels.is_empty() {
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_color(t.colors.text_tertiary)
                    .child(icon("tag", 14., t.colors.text_quaternary))
                    .child(i18n::t(i18n::MAC_ISSUES_ADD_LABEL))
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .children(
                        labels
                            .into_iter()
                            .map(|lb| chip_lg(lb.name, lb.color, Some(120.), cx)),
                    )
                    .child(icon("plus", 14., t.colors.text_tertiary))
                    .into_any_element()
            },
            Some(PickerKind::Label),
            cx,
        ));
        let project_rows = div()
            .flex()
            .flex_col()
            .child(
                self.render_property_row(
                    "Project",
                    project.clone().map_or(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_color(t.colors.text_tertiary)
                            .child(icon("box", 14., t.colors.text_quaternary))
                            .child(i18n::t(i18n::MAC_ISSUES_ADD_TO_PROJECT))
                            .into_any_element(),
                        |p| {
                            val(
                                ui::project_tile(p.icon, p.color.h, 14.).into_any_element(),
                                p.name,
                            )
                        },
                    ),
                    Some(PickerKind::Project),
                    cx,
                ),
            )
            .children(project.as_ref().map(|p| {
                let name = self
                    .milestone_of_issue(issue.id)
                    .and_then(|m| {
                        self.milestone_options(Some(p.id))
                            .into_iter()
                            .find(|o| o.0 == Some(m))
                    })
                    .map(|o| o.1);
                self.render_property_row(
                    "Milestone",
                    name.map_or(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_color(t.colors.text_tertiary)
                            .child(icon("target", 14., t.colors.text_quaternary))
                            .child(i18n::t(i18n::MAC_ISSUES_SET_MILESTONE))
                            .into_any_element(),
                        |n| {
                            val(
                                icon("target", 14., t.colors.text_secondary).into_any_element(),
                                n,
                            )
                        },
                    ),
                    Some(PickerKind::Milestone),
                    cx,
                )
            }));

        let id = f.id;
        let copy_btn = |bid: &'static str,
                        glyph: &'static str,
                        label: &'static str,
                        key: Option<&'static str>,
                        what: CopyField,
                        cx: &mut Context<Self>| {
            ui::bar_button(bid, glyph, false, cx)
                .tooltip_with_shortcut(label, key)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.copy_issue_field(id, what, cx)
                }))
        };
        // Beside the issue; under it on a phone.
        let phone = self.nav.phone();
        let handle = (!phone).then(|| self.rail_resize_handle(cx));
        let copies = div()
            .h(px(TOP_H))
            .flex_none()
            .flex()
            .items_center()
            .justify_end()
            .gap(px(6.))
            .child(copy_btn(
                "copy-link",
                "link",
                i18n::t(i18n::MAC_ISSUES_COPY_LINK),
                crate::keymap::shortcut_for("tracklet::CopyLink"),
                CopyField::Url,
                cx,
            ))
            .child(copy_btn(
                "copy-id",
                "copy",
                i18n::t(i18n::MAC_ISSUES_COPY_ISSUE_ID),
                crate::keymap::shortcut_in("IssueDetail", "issue::CopyIssueId"),
                CopyField::Id,
                cx,
            ))
            .child(copy_btn(
                "copy-branch",
                "git-branch",
                i18n::t(i18n::MAC_ISSUES_COPY_BRANCH_NAME),
                crate::keymap::shortcut_for("tracklet::CopyGitBranch"),
                CopyField::Branch,
                cx,
            ));
        // A heading over its rows, straight on the page.
        let section = |name: &'static str, rows: Div| {
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .h(px(32.))
                        .flex_none()
                        .px(px(8.))
                        .flex()
                        .items_center()
                        .text_size(t.text.body)
                        .text_color(t.colors.text_tertiary)
                        .child(name),
                )
                .child(rows)
        };
        let sections = div()
            .pt(px(26.))
            .flex()
            .flex_col()
            .gap(px(23.))
            .child(section(i18n::t(i18n::MAC_ISSUES_PROPERTIES), rail_rows))
            .child(section(i18n::t(i18n::MAC_ISSUES_LABELS), label_rows))
            .child(section(i18n::t(i18n::MAC_ISSUES_PROJECT), project_rows));
        let width = self.issue_rail_width();
        div()
            .map(|d| match phone {
                true => d
                    .w_full()
                    .h(px(PHONE_RAIL_H))
                    .border_t_1()
                    .border_color(t.colors.border_subtle),
                false => d.w(px(width)).h_full(),
            })
            .relative()
            .children(handle)
            .child(ui::anchor_probe("prop-rail"))
            .flex_none()
            .pr(px(metrics::INSET))
            .pl(px(metrics::INSET))
            .flex()
            .flex_col()
            .child(copies)
            .child(
                div()
                    .id("prop-rail-scroll")
                    .children(lq_container("issue-rail"))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .pb(px(metrics::INSET))
                    .child(sections)
                    .with_scrollbar(),
            )
    }
}
