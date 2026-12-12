//! My issues Activity tab: timeline of `IssueHistory` changes and comments on my issues.
//! Owns: `render_my_activity`. A row opens its issue, scrolled to the comment it is about.
use super::*;
use crate::i18n;
use ui::HoverRowExt as _;

/// One line of the timeline: when, on which issue, by whom, what, and the comment it is about.
struct Event {
    at: i64,
    issue: Uuid,
    actor: Option<Uuid>,
    what: String,
    comment: Option<Uuid>,
}

impl Tracklet {
    /// A click on a timeline row: open its issue and, for a comment, scroll to it.
    fn open_activity(
        &mut self,
        issue: Uuid,
        comment: Option<Uuid>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_detail(issue, window, cx);
        if let Some(comment) = comment {
            self.reveal(issue, RevealSource::Comment(comment), cx);
        }
    }

    /// Timeline of recent changes on issues I created or am assigned to, newest first.
    pub(super) fn render_my_activity(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let l = self.lookup.clone();
        let me = self.me;
        let rows: Vec<AnyElement> = self.sync.read(|c| {
            let mine = |issue: Uuid| {
                c.pool.get(ModelKind::Issue, issue).is_some_and(|r| {
                    r.id_field("assignee_id") == Some(me) || r.id_field("creator_id") == Some(me)
                })
            };
            let name_of = |v: Option<&str>| {
                v.and_then(|v| Uuid::parse_str(v).ok())
                    .and_then(|i| l.states.get(&i))
                    .map(|s| s.name.clone())
            };
            // History entries plus the comments loaded on my issues.
            let mut ev: Vec<Event> = vec![];
            for h in c.pool.all(ModelKind::IssueHistory) {
                let field = h.str("field");
                let Some(issue) = h.id_field("issue_id").filter(|i| mine(*i)) else {
                    continue;
                };
                if field == "thread_resolved" {
                    continue;
                }
                // What GitHub did is on the issue; the status moves it caused show here.
                if field == GIT_HISTORY_FIELD || field == EXTERNAL_HISTORY_FIELD {
                    continue;
                }
                let what = match field {
                    "state_id" => {
                        let status = |key: &str| {
                            name_of(h.get(key).and_then(Value::as_str))
                                .unwrap_or_else(|| i18n::t(i18n::MAC_ISSUES_NONE).into())
                        };
                        let line = i18n::t(i18n::FEED_MOVED);
                        let line = i18n::fill(line, "from", status("from_value"));
                        i18n::fill(&line, "to", status("to_value"))
                    }
                    "label_ids" => i18n::t(i18n::MAC_LISTS_CHANGED_LABELS).to_string(),
                    "assignee_id" => i18n::t(i18n::MAC_LISTS_CHANGED_THE_ASSIGNEE).to_string(),
                    "project_id" => i18n::t(i18n::MAC_LISTS_CHANGED_THE_PROJECT).to_string(),
                    "cycle_id" => i18n::t(i18n::MAC_LISTS_CHANGED_THE_CYCLE).to_string(),
                    _ => i18n::fill(
                        i18n::t(i18n::MAC_LISTS_UPDATED_FIELD),
                        "field",
                        crate::data::history_field(field),
                    ),
                };
                ev.push(Event {
                    at: h.int("created_at"),
                    issue,
                    actor: h.id_field("actor_id"),
                    what,
                    comment: None,
                });
            }
            for cm in c.pool.all(ModelKind::Comment) {
                if let Some(issue) = cm.id_field("issue_id").filter(|i| mine(*i)) {
                    ev.push(Event {
                        at: cm.int("created_at"),
                        issue,
                        actor: cm.id_field("author_id"),
                        what: i18n::t(i18n::MAC_LISTS_COMMENTED_SHORT).into(),
                        comment: Some(cm.id),
                    });
                }
            }
            ev.sort_by_key(|e| std::cmp::Reverse(e.at));
            ev.into_iter()
                .take(200)
                .enumerate()
                .filter_map(|(i, e)| {
                    let Event {
                        at,
                        issue: issue_id,
                        actor: actor_id,
                        what,
                        comment,
                    } = e;
                    let issue = c.pool.get(ModelKind::Issue, issue_id)?;
                    let actor = actor_id.and_then(|a| l.users.get(&a));
                    let name = l.user_name(actor_id.unwrap_or_default());
                    Some(
                        div()
                            .id(("act", i))
                            .pressable(format!("{name} {what}"))
                            .h(t.row_height)
                            .flex_none()
                            .pl(px(metrics::ROW_PAD_L))
                            .pr(px(metrics::ROW_PAD_R))
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .cursor_pointer()
                            .hover_row(cx)
                            .when(ui::probes_enabled(), |d| {
                                d.child(ui::probe(format!("activity-{i}")))
                            })
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.open_activity(issue_id, comment, window, cx)
                            }))
                            .child(avatar(&name, actor.is_some_and(|u| u.is_agent), 16.))
                            .child(
                                div()
                                    .flex_none()
                                    .whitespace_nowrap()
                                    .text_size(t.text.body)
                                    .text_color(t.colors.text)
                                    .font_weight(FontWeight(500.))
                                    .child(name),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .whitespace_nowrap()
                                    .text_size(t.text.body)
                                    .text_color(t.colors.text_secondary)
                                    .child(what),
                            )
                            // The issue gives way first: the time stays on screen.
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(t.text.body)
                                    .text_color(t.colors.text_meta)
                                    .child(format!(
                                        "{} {}",
                                        l.identifier(issue),
                                        issue.str("title")
                                    )),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(t.text.small)
                                    .text_color(t.colors.text_tertiary)
                                    .child(ago(at)),
                            )
                            .into_any_element(),
                    )
                })
                .collect()
        });
        if rows.is_empty() {
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_size(t.text.body)
                .text_color(t.colors.text_tertiary)
                .child(i18n::t(i18n::MAC_LISTS_NO_RECENT_ACTIVITY_ON_YOUR_ISSUES))
                .into_any_element();
        }
        div()
            .id("my-activity")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .children(rows)
            .with_scrollbar()
            .into_any_element()
    }
}
