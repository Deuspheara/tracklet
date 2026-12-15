//! My issues Activity tab: timeline of `IssueHistory` changes and comments on my issues.
//! Owns: `render_my_activity`. A row opens its issue, scrolled to the comment it is about.
use super::state::{Event, Source, Timeline};
use super::*;
use crate::i18n;
use crate::screens::shared::cull::{self, Item};
use std::rc::Rc;
use ui::HoverRowExt as _;

/// The newest entries the timeline lists.
const SHOWN: usize = 200;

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

    /// Recent history entries and loaded comments on issues I created or am assigned to, newest
    /// first. Built again only when the data changes.
    fn timeline(&mut self) -> Rc<Vec<Event>> {
        let (data, me) = (self.data_gen, self.me);
        if let Some(built) = &self.my_ui.timeline
            && built.data == data
            && built.me == me
        {
            return built.events.clone();
        }
        let events = self.sync.read(|c| {
            let mine = |issue: Uuid| {
                c.pool.get(ModelKind::Issue, issue).is_some_and(|r| {
                    r.id_field("assignee_id") == Some(me) || r.id_field("creator_id") == Some(me)
                })
            };
            let event = |r: &Row, source: Source| {
                Some(Event {
                    at: r.int("created_at"),
                    issue: r.id_field("issue_id").filter(|i| mine(*i))?,
                    source,
                })
            };
            let history = c
                .pool
                .all(ModelKind::IssueHistory)
                .filter(|h| {
                    // What GitHub did is on the issue; the status moves it caused show here.
                    let field = h.str("field");
                    field != "thread_resolved"
                        && field != GIT_HISTORY_FIELD
                        && field != EXTERNAL_HISTORY_FIELD
                })
                .filter_map(|h| event(h, Source::History(h.id)));
            let comments = c
                .pool
                .all(ModelKind::Comment)
                .filter_map(|cm| event(cm, Source::Comment(cm.id)));
            let mut all: Vec<Event> = history.chain(comments).collect();
            all.sort_by_key(|e| std::cmp::Reverse(e.at));
            all.truncate(SHOWN);
            all
        });
        let events = Rc::new(events);
        self.my_ui.timeline = Some(Timeline {
            data,
            me,
            events: events.clone(),
        });
        events
    }

    /// What a history entry says.
    fn history_words(&self, h: &Row) -> String {
        let name_of = |v: Option<&str>| {
            v.and_then(|v| Uuid::parse_str(v).ok())
                .and_then(|i| self.lookup.states.get(&i))
                .map(|s| s.name.clone())
        };
        match h.str("field") {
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
            field => i18n::fill(
                i18n::t(i18n::MAC_LISTS_UPDATED_FIELD),
                "field",
                crate::data::history_field(field),
            ),
        }
    }

    /// Timeline of recent changes on issues I created or am assigned to, newest first.
    pub(super) fn render_my_activity(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let l = self.lookup.clone();
        let events = self.timeline();
        if events.is_empty() {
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
        let scroll = self.my_ui.activity_scroll.clone();
        // Only the rows the window can show are built; the others keep their room.
        let row_h = f32::from(t.row_height);
        let window = cull::window_of(
            f32::from(scroll.offset().y),
            self.nav.win_h,
            events.len() as f32 * row_h,
        );
        let rows: Vec<Item> = self.sync.read(|c| {
            events
                .iter()
                .enumerate()
                .filter_map(|(i, e)| {
                    if !cull::shows(&window, i as f32 * row_h, row_h) {
                        return Some(Item::Skipped(row_h));
                    }
                    let (at, issue_id) = (e.at, e.issue);
                    let (actor_id, what, comment) = match e.source {
                        Source::History(id) => {
                            let h = c.pool.get(ModelKind::IssueHistory, id)?;
                            (h.id_field("actor_id"), self.history_words(h), None)
                        }
                        Source::Comment(id) => {
                            let cm = c.pool.get(ModelKind::Comment, id)?;
                            let what = i18n::t(i18n::MAC_LISTS_COMMENTED_SHORT).into();
                            (cm.id_field("author_id"), what, Some(id))
                        }
                    };
                    let issue = c.pool.get(ModelKind::Issue, issue_id)?;
                    let actor = actor_id.and_then(|a| l.users.get(&a));
                    let name = l.user_name(actor_id.unwrap_or_default());
                    Some(Item::Shown(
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
                    ))
                })
                .collect()
        });
        div()
            .id("my-activity")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .flex()
            .flex_col()
            .children(cull::spaced(rows, 0.))
            .with_scrollbar_for(&scroll)
            .into_any_element()
    }
}
