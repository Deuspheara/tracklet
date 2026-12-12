//! Activity feed: collects comments, history events, sub-issues and attachments, merges consecutive events and renders the feed.
//!
//! Owns: `ago_long`, `Tracklet::collect_issue_data`, `history_act`, `render_activity`, `event_line`.
//! Entry points: `collect_issue_data`, `render_activity` (called from `issue_detail::render_issue_detail`).
//! Depends on: `comment_card`, `state`, `git_links`, `data::group_reactions`.
use super::git_links::{actor_lead, branch_rows, git_event_text, git_rows, reads_on};
use super::*;
use crate::data::group_reactions;
use crate::i18n;
use gpui::Div;
use sync_client::Pool;

/// "20h ago" / "3min ago" style relative time used on activity lines.
pub(crate) fn ago_long(ms: i64) -> String {
    let d = (display_now_ms() - ms).max(0) / 1000;
    match d {
        0..=59 => i18n::t(i18n::MAC_ISSUES_JUST_NOW).to_string(),
        60..=3599 => i18n::fill(i18n::t(i18n::MAC_ISSUES_MIN_AGO), "n", (d + 30) / 60),
        3600..=86_399 => i18n::fill(i18n::t(i18n::MAC_ISSUES_H_AGO), "n", d / 3600),
        _ => i18n::fill(i18n::t(i18n::MAC_ISSUES_D_AGO), "n", d / 86_400),
    }
}

/// A cycle in an activity line: its name, or its number when it has none.
fn cycle_words(id: Option<Uuid>, l: &Lookup) -> String {
    match id.and_then(|i| l.cycles.iter().find(|c| c.id == i)) {
        Some(c) if !c.name.is_empty() => c.name.clone(),
        Some(c) => i18n::fill(i18n::t(i18n::ISSUE_CYCLE_NUMBER), "number", c.number),
        None => i18n::t(i18n::MAC_ISSUES_A_CYCLE).to_string(),
    }
}

impl Tracklet {
    /// Read the issue, its activity, sub-issues and attachments under one pool read.
    pub(crate) fn collect_issue_data(
        &self,
        id: Uuid,
        l: &Lookup,
        t: &Theme,
        cx: &mut Context<Self>,
    ) -> IssueData {
        self.sync.read(|c| {
            let issue = c.pool.get(ModelKind::Issue, id).cloned();
            let mut acts: Vec<Act> = vec![];
            // Threads: roots in time order, each followed by its replies (unless folded).
            let all: Vec<&Row> = c
                .pool
                .by_index(ModelKind::Comment, "issue_id", id)
                .collect();
            let ids: std::collections::HashSet<Uuid> = all.iter().map(|r| r.id).collect();
            let mut roots: Vec<&Row> = all
                .iter()
                .copied()
                .filter(|r| r.id_field("parent_id").is_none_or(|p| !ids.contains(&p)))
                .collect();
            roots.sort_by_key(|r| r.int("created_at"));
            let (collapsed, editing) = self
                .detail
                .as_ref()
                .map_or((Default::default(), None), |d| {
                    (d.collapsed.clone(), d.editing.clone())
                });
            let editor_of = |cid: Uuid| {
                editing
                    .as_ref()
                    .filter(|(e, _)| *e == cid)
                    .map(|(_, i)| i.clone())
            };
            let mut reactions = group_reactions(
                c.pool.by_index(ModelKind::Reaction, "issue_id", id),
                self.me,
            );
            let picking = self
                .detail
                .as_ref()
                .and_then(|d| d.reaction_picker.as_ref())
                .map(|p| p.anchor.clone());
            let mut n = 0;
            for root in roots {
                let mut replies: Vec<&Row> = all
                    .iter()
                    .copied()
                    .filter(|r| r.id_field("parent_id") == Some(root.id))
                    .collect();
                replies.sort_by_key(|r| r.int("created_at"));
                let folded = collapsed.contains(&root.id);
                let mut view = |depth, replies, cid: Uuid| CommentView {
                    depth,
                    replies,
                    folded,
                    me: self.me,
                    editor: editor_of(cid),
                    reactions: reactions.remove(&Some(cid)).unwrap_or_default(),
                    picking: picking.as_deref() == Some(header_anchor(cid).as_str()),
                };
                acts.push(self.render_comment_card(
                    n,
                    root,
                    l,
                    t,
                    view(0, replies.len(), root.id),
                    cx,
                ));
                n += 1;
                if !folded {
                    for rep in replies {
                        let mut a = self.render_comment_card(n, rep, l, t, view(1, 0, rep.id), cx);
                        // Keep a reply under its thread when events are merged by time.
                        a.at = root.int("created_at");
                        acts.push(a);
                        n += 1;
                    }
                }
            }
            for r in c.pool.by_index(ModelKind::IssueHistory, "issue_id", id) {
                acts.push(Self::history_act(r, &c.pool, l, t));
            }
            acts.extend(self.description_acts(&c.pool, id, l, t, cx));
            acts.sort_by_key(|a| a.at); // stable: replies stay right after their root
            let subs: Vec<SubRow> = c
                .pool
                .by_index(ModelKind::Issue, "parent_id", id)
                .filter(|r| !is_trashed(&c.pool, r.id))
                .map(|r| {
                    let st = r.id_field("state_id").and_then(|s| l.states.get(&s));
                    SubRow {
                        id: r.id,
                        key: r.str("sort_key").to_string(),
                        kind: st.map_or(1, |s| s.kind),
                        color: st.map_or(t.colors.text_tertiary, |s| s.color),
                        title: r.str("title").to_string(),
                        labels: r
                            .ids("label_ids")
                            .iter()
                            .filter_map(|x| l.labels.get(x))
                            .take(3)
                            .map(|x| (x.name.clone(), x.color))
                            .collect(),
                        assignee: r
                            .id_field("assignee_id")
                            .and_then(|a| l.users.get(&a))
                            .map(|u| (u.name.clone(), u.is_agent)),
                    }
                })
                .collect();
            let mut subs = subs;
            subs.sort_by(|a, b| a.key.cmp(&b.key));
            let attachments: Vec<crate::attach::AttRow> = c
                .pool
                .by_index(ModelKind::Attachment, "issue_id", id)
                .map(|r| crate::attach::AttRow {
                    id: r.id,
                    name: r.str("filename").to_string(),
                    size: r.int("size"),
                    content_type: r.str("content_type").to_string(),
                    key: r.str("s3_key").to_string(),
                })
                .collect();
            let mut first_at: Vec<i64> = acts.iter().map(|a| a.at).collect();
            first_at.extend(
                c.pool
                    .by_index(ModelKind::Attachment, "issue_id", id)
                    .map(|r| r.int("created_at")),
            );
            let branches = branch_rows(&c.pool, id, l);
            IssueData {
                issue,
                acts,
                subs,
                attachments,
                reactions: reactions.remove(&None).unwrap_or_default(),
                first_at,
                links: git_rows(&c.pool, id, &branches),
                branches,
            }
        })
    }

    /// Activity entry for one issue-history row (field change or resolved thread).
    fn history_act(r: &Row, pool: &Pool, l: &Lookup, t: &Theme) -> Act {
        let actor = r.id_field("actor_id").unwrap_or_default();
        let u = l.users.get(&actor);
        let github = actor == l.github;
        let mark = if github {
            Some("github")
        } else if actor == l.gitlab {
            Some("gitlab")
        } else {
            None
        };
        let name = l.user_name(actor);
        let is_agent = u.is_some_and(|u| u.is_agent);
        let field = r.str("field").to_string();
        if field == "thread_resolved" {
            return Act {
                at: r.int("created_at"),
                ev: None,
                el: Some(
                    div()
                        .mx(px(-9.))
                        .my(px(11.))
                        .h(px(41.))
                        .px(px(16.))
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .rounded(t.radii.lg)
                        .bg(t.colors.raised)
                        .border_1()
                        .border_color(t.colors.border_subtle)
                        .text_size(t.text.body)
                        .text_color(t.colors.text_tertiary)
                        .child(icon("check", 16., t.colors.ok))
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .gap(px(4.))
                                .child(
                                    div()
                                        .font_weight(FontWeight(500.))
                                        .text_color(t.colors.text)
                                        .child(name),
                                )
                                .child(i18n::t(i18n::MAC_ISSUES_RESOLVED_THREAD)),
                        )
                        .child(icon("chevrons-up-down", 14., t.colors.text_tertiary))
                        .into_any_element(),
                ),
            };
        }
        let from_v = r.get("from_value").and_then(Value::as_str);
        let to_v = r.get("to_value").and_then(Value::as_str);
        let show = |v: Option<&str>| -> String {
            let Some(v) = v else {
                return i18n::t(i18n::MAC_ISSUES_NONE).into();
            };
            let uid = Uuid::parse_str(v).ok();
            match field.as_str() {
                "state_id" => uid
                    .and_then(|i| l.states.get(&i))
                    .map_or(v.to_string(), |s| s.name.clone()),
                "assignee_id" | "delegate_agent_id" => {
                    uid.map(|i| l.user_name(i)).unwrap_or_else(|| v.to_string())
                }
                "project_id" => uid
                    .and_then(|i| l.projects.iter().find(|p| p.id == i))
                    .map_or(v.to_string(), |p| p.name.clone()),
                "label_ids" => uid
                    .and_then(|i| l.labels.get(&i))
                    .map_or(v.to_string(), |lb| lb.name.clone()),
                "priority" => v
                    .parse()
                    .map(|p: i64| priority_label(p).to_string())
                    .unwrap_or_else(|_| v.to_string()),
                "cycle_id" => cycle_words(uid, l),
                "parent_id" => uid.and_then(|i| pool.get(ModelKind::Issue, i)).map_or_else(
                    || i18n::t(i18n::MAC_ISSUES_AN_ISSUE).to_string(),
                    |parent| l.identifier(parent),
                ),
                "due_date" => v
                    .parse()
                    .map_or_else(|_| v.to_string(), crate::data::iso_date),
                _ => v.to_string(),
            }
        };
        let label_color = |v: Option<&str>| {
            let v = v?;
            let by_id = Uuid::parse_str(v).ok().and_then(|i| l.labels.get(&i));
            by_id
                .or_else(|| l.labels.values().find(|lb| lb.name == v))
                .map(|lb| lb.color)
        };
        let plain = |s: String| div().child(s).into_any_element();
        let tertiary = t.colors.text_tertiary;
        let lead_avatar = actor_lead(mark, &name, is_agent, tertiary);
        let (lead, what): (AnyElement, AnyElement) = match field.as_str() {
            GIT_HISTORY_FIELD | EXTERNAL_HISTORY_FIELD => {
                (lead_avatar, plain(git_event_text(from_v, to_v)))
            }
            "project_id" => {
                let lead = match to_v
                    .and_then(|v| Uuid::parse_str(v).ok())
                    .and_then(|i| l.projects.iter().find(|p| p.id == i))
                {
                    Some(p) => ui::project_tile(p.icon, p.color.h, 16.).into_any_element(),
                    None => icon("box", 16., tertiary).into_any_element(),
                };
                match to_v {
                    Some(_) => (
                        lead,
                        plain(i18n::fill(
                            i18n::t(i18n::MAC_ISSUES_ADDED_TO_PROJECT),
                            "name",
                            show(to_v),
                        )),
                    ),
                    None => (
                        lead,
                        plain(i18n::t(i18n::MAC_ISSUES_REMOVED_FROM_PROJECT).to_string()),
                    ),
                }
            }
            "assignee_id" => (
                lead_avatar,
                match (to_v, to_v == Some(&actor.to_string())) {
                    (None, _) => plain(i18n::t(i18n::MAC_ISSUES_REMOVED_THE_ASSIGNEE).into()),
                    (Some(_), true) => plain(i18n::t(i18n::MAC_ISSUES_SELF_ASSIGNED).into()),
                    (Some(_), false) => plain(i18n::fill(
                        i18n::t(i18n::MAC_ISSUES_ASSIGNED_TO),
                        "name",
                        show(to_v),
                    )),
                },
            ),
            "label_ids" => {
                let (verb, v) = if to_v.is_some() {
                    (i18n::t(i18n::MAC_ISSUES_ADDED_LABEL), to_v)
                } else {
                    (i18n::t(i18n::MAC_ISSUES_REMOVED_LABEL), from_v)
                };
                let dot = label_color(v).unwrap_or(tertiary);
                (
                    icon("tag", 16., tertiary).into_any_element(),
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(verb)
                        .child(div().size(px(6.)).rounded_full().bg(dot))
                        .child(show(v))
                        .into_any_element(),
                )
            }
            other => {
                let line = i18n::t(i18n::MAC_ISSUES_CHANGED);
                let line = i18n::fill(line, "what", crate::data::history_field(other));
                let line = i18n::fill(&line, "from", show(from_v));
                (lead_avatar, plain(i18n::fill(&line, "to", show(to_v))))
            }
        };
        let at = r.int("created_at");
        Act {
            at,
            el: None,
            ev: Some(Ev {
                actor,
                name: if is_agent {
                    i18n::fill(i18n::t(i18n::MAC_ISSUES_AGENT_SUFFIX), "name", &name)
                } else {
                    name
                },
                lead,
                what,
            }),
        }
    }

    /// Activity header (subscribers) and the feed: created line plus merged events.
    pub(crate) fn render_activity(
        &self,
        f: &IssueFacts,
        acts: Vec<Act>,
        first_at: &[i64],
        cx: &mut Context<Self>,
    ) -> (Div, Div) {
        let t = theme(cx);
        let issue = &f.issue;
        let assignee = f.assignee.clone();
        let creator = f.creator.clone();
        let (issue_id, subscribed) = (f.id, self.is_subscribed(f.id));
        // Consecutive events by the same actor within 5 s read as one line ("self-assigned ... and added label").
        let mut act_els: Vec<AnyElement> = vec![];
        let mut pending: Option<(i64, Ev)> = None;
        let flush = |p: &mut Option<(i64, Ev)>, out: &mut Vec<AnyElement>| {
            if let Some((at, e)) = p.take() {
                out.push(Self::render_event_line(e.lead, e.name, e.what, at, &t));
            }
        };
        for a in acts {
            match (a.el, a.ev) {
                (Some(el), _) => {
                    flush(&mut pending, &mut act_els);
                    act_els.push(el);
                }
                (None, Some(ev)) => match pending.as_mut() {
                    Some((at, p)) if reads_on(p.actor, &ev, f.l.github, a.at - *at) => {
                        let prev = std::mem::replace(&mut p.what, div().into_any_element());
                        p.what = div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .child(prev)
                            .child(i18n::t(i18n::MAC_ISSUES_AND))
                            .child(ev.what)
                            .into_any_element();
                        *at = a.at;
                    }
                    _ => {
                        flush(&mut pending, &mut act_els);
                        pending = Some((a.at, ev));
                    }
                },
                _ => {}
            }
        }
        flush(&mut pending, &mut act_els);

        let first_activity = first_at.iter().copied().min();
        let created_at = issue
            .int("created_at")
            .min(first_activity.unwrap_or(i64::MAX));
        let creator_name = creator
            .as_ref()
            .map_or(i18n::t(i18n::MAC_ISSUES_SOMEONE).to_string(), |u| {
                u.name.clone()
            });
        let created_line = Self::render_event_line(
            avatar(
                &creator_name,
                creator.as_ref().is_some_and(|u| u.is_agent),
                16.,
            )
            .into_any_element(),
            creator_name.clone(),
            div()
                .child(i18n::t(i18n::MAC_ISSUES_CREATED_THE_ISSUE))
                .into_any_element(),
            created_at,
            &t,
        );
        let subscribers: Vec<(String, bool)> = {
            let mut v: Vec<(String, bool)> = vec![];
            for u in [creator.as_ref(), assignee.as_ref()].into_iter().flatten() {
                if !v.iter().any(|(n, _)| *n == u.name) {
                    v.push((u.name.clone(), u.is_agent));
                }
            }
            v
        };
        let head = div()
            .mt(px(24.))
            .h(px(20.))
            .flex()
            .items_center()
            .text_size(px(15.))
            .font_weight(FontWeight(500.))
            .text_color(t.colors.text)
            .child(i18n::t(i18n::MAC_ISSUES_ACTIVITY))
            .child(div().flex_1())
            .child(
                div()
                    .id("unsubscribe")
                    .pressable_toggled(i18n::t(i18n::MAC_ISSUES_SUBSCRIBED), subscribed)
                    .mr(px(10.))
                    .px(px(8.))
                    .h(px(24.))
                    .flex()
                    .items_center()
                    .rounded_full()
                    .cursor_pointer()
                    .hover_bg(t.colors.row_hover, t.radii.pill)
                    .text_size(t.text.small)
                    .font_weight(FontWeight(400.))
                    .text_color(t.colors.text_tertiary)
                    .tooltip_with_shortcut(
                        if subscribed {
                            i18n::t(i18n::MAC_ISSUES_UNSUBSCRIBE_FROM_NOTIFICATIONS)
                        } else {
                            i18n::t(i18n::MAC_ISSUES_SUBSCRIBE_TO_NOTIFICATIONS)
                        },
                        crate::keymap::shortcut_in("IssueDetail", "issue::ToggleSubscribe"),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.toggle_subscription(&[issue_id], cx)
                    }))
                    .child(if subscribed {
                        i18n::t(i18n::MAC_ISSUES_UNSUBSCRIBE)
                    } else {
                        i18n::t(i18n::MAC_ISSUES_SUBSCRIBE)
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .children(subscribers.iter().enumerate().map(|(i, (n, a))| {
                        div()
                            .when(i > 0, |d| d.ml(px(-6.)))
                            .rounded_full()
                            .border_2()
                            .border_color(t.colors.canvas)
                            .child(avatar(n, *a, 20.))
                    })),
            );
        let list = div()
            .mt(px(21.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(created_line)
            .children(act_els);
        (head, list)
    }

    /// System event line: 16px lead (avatar or glyph), 12px tertiary text, relative time.
    pub(crate) fn render_event_line(
        lead: AnyElement,
        who: String,
        what: AnyElement,
        at: i64,
        t: &Theme,
    ) -> AnyElement {
        let text = t.colors.text_tertiary;
        div()
            .h(px(24.))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(t.text.small)
            .text_color(text)
            .child(div().size(px(16.)).flex_none().child(lead))
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(div().flex_none().child(who))
                    .child(what),
            )
            .child(
                div()
                    .flex_none()
                    .text_color(t.colors.text_tertiary)
                    .child(format!("· {}", ago_long(at))),
            )
            .into_any_element()
    }
}
