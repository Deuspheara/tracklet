//! Inbox preview pane: embedded issue view for the selected notification.
//! Owns: `render_inbox_preview`.
//! Depends on: `preview_comment`, `shared::reactions`.
use super::*;
use crate::data::group_reactions;
use crate::i18n;
use crate::screens::shared::reactions::ReactionBar;

impl Tracklet {
    // ------------------------------------------------------------------ preview pane
    /// Read-only embedded issue (breadcrumb, property chips, title, description, activity). `Enter`
    /// opens the full editable issue.
    pub(super) fn render_inbox_preview(
        &mut self,
        issue_id: Uuid,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let l = self.lookup.clone();
        let nid = self.inbox_ui.sel.unwrap_or_default();
        struct Ev {
            at: i64,
            el: AnyElement,
        }
        let data = self.sync.read(|c| {
            let issue = c.pool.get(ModelKind::Issue, issue_id)?.clone();
            let mut evs: Vec<Ev> = vec![];
            let mut reactions = group_reactions(
                c.pool.by_index(ModelKind::Reaction, "issue_id", issue_id),
                self.me,
            );
            for cm in c.pool.by_index(ModelKind::Comment, "issue_id", issue_id) {
                let groups = reactions.remove(&Some(cm.id)).unwrap_or_default();
                evs.push(Ev {
                    at: cm.int("created_at"),
                    el: self.render_preview_comment(cm, &groups, cx),
                });
            }
            for h in c
                .pool
                .by_index(ModelKind::IssueHistory, "issue_id", issue_id)
            {
                let field = h.str("field").to_string();
                if field == "thread_resolved" {
                    continue;
                }
                let actor = h.id_field("actor_id");
                let u = actor.and_then(|a| l.users.get(&a));
                let name = u.map_or(i18n::t(i18n::MAC_LISTS_SOMEONE).to_string(), |u| {
                    u.name.clone()
                });
                let sname = |v: Option<&str>| {
                    v.and_then(|v| Uuid::parse_str(v).ok())
                        .and_then(|i| l.states.get(&i))
                        .map_or(i18n::t(i18n::MAC_ISSUES_NONE).to_string(), |s| {
                            s.name.clone()
                        })
                };
                let from = h.get("from_value").and_then(Value::as_str);
                let to = h.get("to_value").and_then(Value::as_str);
                let (lead, what): (AnyElement, String) = if field == "state_id" {
                    let sk = to
                        .and_then(|v| Uuid::parse_str(v).ok())
                        .and_then(|i| l.states.get(&i));
                    (
                        status_icon(
                            sk.map_or(1, |s| s.kind),
                            sk.map_or(t.colors.accent, |s| s.color),
                            14.,
                        ),
                        {
                            let line = i18n::t(i18n::FEED_MOVED);
                            let line = i18n::fill(line, "from", sname(from));
                            i18n::fill(&line, "to", sname(to))
                        },
                    )
                } else {
                    let nm = |v: Option<&str>| -> String {
                        let id = v.and_then(|v| Uuid::parse_str(v).ok());
                        match field.as_str() {
                            "project_id" => id
                                .and_then(|i| l.projects.iter().find(|p| p.id == i))
                                .map_or(String::new(), |p| p.name.clone()),
                            "assignee_id" | "delegate_agent_id" => {
                                id.map(|i| l.user_name(i)).unwrap_or_default()
                            }
                            "label_ids" => id
                                .and_then(|i| l.labels.get(&i))
                                .map(|x| x.name.clone())
                                .or_else(|| v.map(str::to_string))
                                .unwrap_or_default(),
                            _ => v.map(str::to_string).unwrap_or_default(),
                        }
                    };
                    let text = match (field.as_str(), from, to) {
                        ("project_id", _, Some(_)) => {
                            i18n::fill(i18n::t(i18n::MAC_LISTS_ADDED_TO_PROJECT), "name", nm(to))
                        }
                        ("project_id", _, None) => {
                            i18n::t(i18n::MAC_LISTS_REMOVED_FROM_PROJECT).to_string()
                        }
                        ("assignee_id", _, Some(_)) => {
                            i18n::fill(i18n::t(i18n::MAC_LISTS_ASSIGNED_TO), "name", nm(to))
                        }
                        ("assignee_id", _, None) => i18n::t(i18n::MAC_LISTS_UNASSIGNED).to_string(),
                        ("label_ids", _, Some(_)) => {
                            i18n::fill(i18n::t(i18n::MAC_LISTS_ADDED_LABEL), "name", nm(to))
                        }
                        ("label_ids", Some(_), None) => {
                            i18n::fill(i18n::t(i18n::MAC_LISTS_REMOVED_LABEL), "name", nm(from))
                        }
                        _ => i18n::fill(
                            i18n::t(i18n::MAC_LISTS_UPDATED_FIELD),
                            "field",
                            crate::data::history_field(&field),
                        ),
                    };
                    (
                        avatar(&name, u.is_some_and(|u| u.is_agent), 16.).into_any_element(),
                        text,
                    )
                };
                evs.push(Ev {
                    at: h.int("created_at"),
                    el: div()
                        .h(px(24.))
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(t.text.small)
                        .text_color(t.colors.text.opacity(0.72))
                        .child(div().size(px(16.)).flex_none().child(lead))
                        .child(format!("{name} {what}"))
                        .child(
                            div()
                                .text_color(t.colors.text_tertiary)
                                .child(format!("· {}", ago_long(h.int("created_at")))),
                        )
                        .into_any_element(),
                });
            }
            evs.sort_by_key(|e| e.at);
            let desc = match issue.get("description") {
                Some(Value::Bytes(b)) => crate::data::shown(b).text.clone(),
                _ => String::new(),
            };
            let own = reactions.remove(&None).unwrap_or_default();
            Some((issue, evs, desc, own))
        });
        let Some((issue, evs, desc, own_reactions)) = data else {
            return self.render_inbox_empty(cx);
        };
        self.register_files(issue_id, cx);
        let files: Vec<crate::attach::AttRow> = self.sync.read(|c| {
            c.pool
                .by_index(model::ModelKind::Attachment, "issue_id", issue_id)
                .map(crate::attach::AttRow::from_record)
                .collect()
        });
        let attachments = self.attachment_section(issue_id, &files, cx);
        let bar = ReactionBar {
            issue: issue_id,
            comment: None,
            groups: &own_reactions,
        };
        let reaction_chips = self.render_reaction_bar(bar, &l, cx);
        let add_reaction = self.add_reaction_button(crate::app::ISSUE_REACTION_ANCHOR, None, cx);
        let st = issue
            .id_field("state_id")
            .and_then(|s| l.states.get(&s))
            .cloned();
        let project = issue
            .id_field("project_id")
            .and_then(|p| l.projects.iter().position(|x| x.id == p));
        let assignee = issue
            .id_field("assignee_id")
            .and_then(|a| l.users.get(&a))
            .cloned();
        let creator = issue
            .id_field("creator_id")
            .and_then(|a| l.users.get(&a))
            .cloned();
        let team = issue
            .id_field("team_id")
            .and_then(|tid| l.team(tid))
            .cloned();
        let prio = issue.int("priority");
        let lab: Vec<_> = issue
            .ids("label_ids")
            .iter()
            .filter_map(|x| l.labels.get(x).cloned())
            .collect();
        let pchip = |lead: AnyElement, label: String| -> gpui::Div {
            div()
                .h(px(21.))
                .px(px(8.))
                .flex()
                .max_w_full()
                .overflow_hidden()
                .items_center()
                .gap(px(6.))
                .rounded_full()
                .border_1()
                .border_color(t.colors.border_subtle)
                .bg(t.colors.canvas)
                .text_size(t.text.small)
                .font_weight(FontWeight(500.))
                .text_color(t.colors.text_secondary)
                .child(div().flex_none().child(lead))
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(label),
                )
        };
        let top = div()
            .h(px(metrics::BAR_H))
            .flex_none()
            .min_w_0()
            .overflow_hidden()
            .pl(px(20.))
            .pr(px(20.))
            .flex()
            .items_center()
            .gap(px(7.))
            .when_some(team.clone(), |d, tm| {
                let tid = tm.id;
                d.child(
                    div()
                        .id("pv-team-crumb")
                        .pressable(tm.name.clone())
                        .flex_none()
                        .cursor_pointer()
                        .rounded_full()
                        .hover_bg(t.colors.row_hover, px(8.))
                        .tooltip_with_shortcut(i18n::t(i18n::MAC_LISTS_TEAM_ISSUES), None)
                        .child(avatar(&tm.name, true, 16.))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.set_view(View::Team(tid), window, cx)
                        })),
                )
            })
            .child(icon("chevron-right", 12., t.colors.text_quaternary))
            .when_some(project, |d, pi| {
                let p = &l.projects[pi];
                d.child(ui::project_tile(p.icon, p.color.h, 14.))
                    .child({
                        let pid = p.id;
                        div()
                            .id("pv-project-crumb")
                            .pressable(p.name.clone())
                            .min_w_0()
                            .cursor_pointer()
                            .text_size(t.text.body)
                            .text_color(t.colors.text_secondary)
                            .hover(|s| s.text_color(t.colors.text))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.set_view(View::Project(pid), window, cx)
                            }))
                            .child(ui::truncate_with_tooltip(
                                "pv-project-name",
                                p.name.clone(),
                                t.text.body,
                            ))
                    })
                    .child(icon("chevron-right", 12., t.colors.text_quaternary))
            })
            .child(
                div()
                    .id("pv-issue-crumb")
                    .pressable(l.identifier(&issue))
                    .flex_none()
                    .cursor_pointer()
                    .text_size(t.text.body)
                    .font_weight(FontWeight(500.))
                    .hover(|s| s.text_color(t.colors.text_secondary))
                    .tooltip_with_shortcut(i18n::t(i18n::MAC_LISTS_OPEN_ISSUE), Some("↵"))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.run_cmd(PaletteCmd::Open(issue_id), window, cx)
                    }))
                    .child(l.identifier(&issue)),
            )
            .children(self.render_preview_issue_buttons(issue_id, cx))
            .child(div().flex_1())
            .child(self.render_preview_subscribe_button(issue_id, cx))
            .child(
                icon_btn("pv-snooze", "alarm-clock", cx)
                    .size(px(28.))
                    .child(ui::trigger_bounds("pv-snooze"))
                    .when(self.inbox_ui.menu == Some(InboxMenu::Snooze), |d| {
                        d.bg(t.colors.row_hover)
                    })
                    .tooltip_with_shortcut(
                        i18n::t(i18n::MAC_LISTS_SNOOZE),
                        crate::keymap::shortcut_for("tracklet::InboxSnooze"),
                    )
                    .on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.inbox_toggle_snooze_menu(cx)
                        }),
                    ),
            )
            .child(
                icon_btn("pv-done", "circle-check", cx)
                    .size(px(28.))
                    .when(ui::probes_enabled(), |d| {
                        d.child(ui::probe("pv-done".to_string()))
                    })
                    .tooltip_with_shortcut(
                        i18n::t(i18n::MAC_LISTS_MARK_AS_DONE),
                        crate::keymap::shortcut_for("tracklet::ArchiveSelected"),
                    )
                    .on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| this.archive_notification(cx)),
                    ),
            );
        let chips = div()
            .flex_none()
            .pl(px(22.))
            .pr(px(19.))
            .pb(px(7.5))
            .pt(px(6.5))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .when_some(st.clone(), |d, s| {
                d.child(pchip(
                    status_pop(("preview", issue_id), s.kind, s.color, 14.),
                    s.name.clone(),
                ))
            })
            .child(pchip(
                priority_pop(("preview", issue_id), prio, cx),
                crate::data::priority_label(prio).to_string(),
            ))
            .when_some(assignee, |d, u| {
                d.child(pchip(
                    avatar(&u.name, u.is_agent, 16.).into_any_element(),
                    u.name,
                ))
            })
            .when_some(project, |d, pi| {
                let p = &l.projects[pi];
                d.child(pchip(
                    ui::project_tile(p.icon, p.color.h, 14.).into_any_element(),
                    p.name.clone(),
                ))
            })
            .children(
                lab.into_iter()
                    .map(|lb| chip_lg(lb.name, lb.color, Some(120.), cx)),
            )
            .child(div().flex_1())
            .children(self.render_preview_copy_buttons(issue_id, cx));
        let creator_name = creator
            .as_ref()
            .map_or(i18n::t(i18n::MAC_LISTS_SOMEONE).to_string(), |u| {
                u.name.clone()
            });
        let created_line = div()
            .h(px(24.))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(t.text.small)
            .text_color(t.colors.text.opacity(0.72))
            .child(avatar(
                &creator_name,
                creator.as_ref().is_some_and(|u| u.is_agent),
                16.,
            ))
            .child(format!(
                "{creator_name} {}",
                i18n::t(i18n::MAC_ISSUES_CREATED_THE_ISSUE)
            ))
            .child(
                div()
                    .text_color(t.colors.text_tertiary)
                    .child(format!("· {}", ago_long(issue.int("created_at")))),
            );
        // The preview is read-only: writing happens on the issue, which this opens.
        let composer = div()
            .id("pv-composer")
            .pressable(i18n::t(i18n::MAC_LISTS_WRITE_ACOMMENT))
            .cursor_pointer()
            .hover(|s| s.border_color(t.colors.border_strong))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open_preview_composer(issue_id, window, cx)
            }))
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe("pv-composer".to_string()))
            })
            .mt(px(15.))
            .mx(px(-9.))
            .rounded(t.radii.lg)
            .bg(t.colors.raised)
            .border_1()
            .border_color(t.colors.border_subtle)
            .px(px(16.))
            .pt(px(13.))
            .pb(px(14.))
            .min_h(px(83.))
            .flex()
            .flex_col()
            .justify_between()
            .text_size(px(14.))
            .text_color(t.colors.text_tertiary)
            .child(i18n::t(i18n::MAC_LISTS_LEAVE_ACOMMENT))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        icon_btn("pv-attach2", "paperclip", cx)
                            .tooltip_with_shortcut(i18n::t(i18n::MAC_LISTS_ATTACH_FILE), None)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                this.pick_files(issue_id, cx)
                            })),
                    )
                    .child(
                        div()
                            .size(px(24.))
                            .rounded_full()
                            .border_1()
                            .border_color(t.colors.border_subtle)
                            .bg(t.colors.control)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon("arrow-up", 14., t.colors.text_secondary)),
                    ),
            );
        let content = div()
            .id("inbox-preview-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.inbox_ui.preview_scroll)
            .px(px(58.5))
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .w_full()
                    .max_w(px(metrics::CONTENT_MAX))
                    .pt(px(36.))
                    .pb(px(44.))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .font_family(ui::FONT_DISPLAY)
                            .text_size(t.text.heading)
                            .line_height(px(28.))
                            .font_weight(FontWeight(600.))
                            .child(issue.str("title").to_string()),
                    )
                    .child(
                        div()
                            .mt(px(26.))
                            .text_size(px(14.8))
                            .line_height(px(24.))
                            .text_color(t.colors.text_secondary)
                            .child(ui::read_text("pv-description", 0, desc)),
                    )
                    .children(attachments)
                    .child(
                        div()
                            .mt(px(28.5))
                            .min_h(px(24.))
                            .px(px(6.))
                            .flex()
                            .items_start()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .min_w_0()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(6.))
                                    .children(reaction_chips)
                                    .child(add_reaction),
                            )
                            .child(
                                icon_btn("pv-attach", "paperclip", cx)
                                    .tooltip_with_shortcut(
                                        i18n::t(i18n::MAC_LISTS_ATTACH_FILE),
                                        None,
                                    )
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                        this.pick_files(issue_id, cx)
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .id("pv-add-sub")
                            .pressable(i18n::t(i18n::MAC_LISTS_ADD_SUB_ISSUES))
                            .cursor_pointer()
                            .rounded_full()
                            .hover(|s| s.text_color(t.colors.text))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.run_cmd(PaletteCmd::Open(issue_id), window, cx);
                                this.open_sub_composer(window, cx)
                            }))
                            .when(ui::probes_enabled(), |d| {
                                d.child(ui::probe("pv-add-sub".to_string()))
                            })
                            .mt(px(14.))
                            .h(px(28.))
                            .pl(px(14.8))
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child(icon("plus", 14., t.colors.text_tertiary))
                            .child(i18n::t(i18n::MAC_LISTS_ADD_SUB_ISSUES)),
                    )
                    .child(
                        div()
                            .mt(px(46.5))
                            .h(px(20.))
                            .flex()
                            .items_center()
                            .text_size(px(15.))
                            .font_weight(FontWeight(500.))
                            .child(i18n::t(i18n::MAC_LISTS_ACTIVITY))
                            .child(div().flex_1())
                            .child(
                                div()
                                    .id("pv-unsubscribe")
                                    .pressable(i18n::t(i18n::MAC_LISTS_SUBSCRIBE))
                                    .cursor_pointer()
                                    .hover(|s| s.text_color(t.colors.text))
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                        this.toggle_subscription(&[issue_id], cx)
                                    }))
                                    .mr(px(10.))
                                    .text_size(t.text.small)
                                    .font_weight(FontWeight(400.))
                                    .text_color(t.colors.text_tertiary)
                                    .child(if self.is_subscribed(issue_id) {
                                        i18n::t(i18n::MAC_LISTS_UNSUBSCRIBE)
                                    } else {
                                        i18n::t(i18n::MAC_LISTS_SUBSCRIBE)
                                    }),
                            )
                            .child(avatar(&creator_name, false, 20.)),
                    )
                    .child(
                        div()
                            .mt(px(21.))
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(created_line)
                            .children(evs.into_iter().map(|e| e.el)),
                    )
                    .child(composer),
            )
            .with_scrollbar_for(&self.inbox_ui.preview_scroll);
        let _ = nid;
        div()
            .id("inbox-preview")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(top)
            .child(chips)
            .child(content)
            .into_any_element()
    }
}
