//! Inbox list pane: visible-notification query and the scrolling list.
//! Owns: `inbox_visible`, `inbox_total`, `nrow`, `inbox_issue_of`, `inbox_pos`, `render_inbox_list`.
//! Depends on: `state`, `row` for rows, `shared::exit` for rows leaving.
use super::*;
use crate::i18n;
use crate::screens::shared::cull::{self, Item};
use crate::screens::shared::exit;
use crate::screens::shared::layout_probe::lq_container;

/// Padding above the first row, and the height of the "n hidden" line under the last.
const LIST_TOP: f32 = 4.;
const HIDDEN_H: f32 = 36.;
/// Height of a filter chip (its hover fill follows the pill).
const CHIP_H: f32 = 24.;

impl Tracklet {
    // ------------------------------------------------------------------ data
    /// Notifications to show, in display order: not archived, not snoozed (unless shown), filtered,
    /// ordered newest first (or oldest / unread first). The selected one always stays visible.
    pub fn inbox_visible(&self) -> Vec<Uuid> {
        let me = self.me;
        let ui = &self.inbox_ui;
        let now = display_now_ms();
        let mut v: Vec<(i64, bool, Uuid)> = self.sync.read(|c| {
            c.pool
                .by_index(ModelKind::Notification, "user_id", me)
                .filter(|r| {
                    let about = r.id_field("issue_id");
                    if r.int("kind") == KIND_DOCUMENT {
                        // Gone or archived documents have nothing to show.
                        return about
                            .and_then(|d| c.pool.get(ModelKind::Document, d))
                            .is_some_and(|d| d.get("archived_at").is_none_or(Value::is_null));
                    }
                    about.is_none_or(|i| !is_trashed(&c.pool, i))
                })
                .filter_map(|r| {
                    let keep_sel = ui.sel == Some(r.id);
                    let unread = r.get("read_at").is_some_and(Value::is_null);
                    let (snz, arch) = c
                        .pool
                        .get(
                            ModelKind::NotificationState,
                            model::notification_state_id(r.id),
                        )
                        .map(|s| {
                            (
                                s.get("snoozed_until").and_then(Value::as_int),
                                s.get("archived_at").and_then(Value::as_int),
                            )
                        })
                        .unwrap_or_default();
                    if ui.archived.contains(&r.id) || arch.is_some() {
                        return None;
                    }
                    if !keep_sel {
                        let snoozed_until = ui.snoozed.get(&r.id).copied().or(snz);
                        if !ui.show_snoozed && snoozed_until.is_some_and(|u| u > now) {
                            return None;
                        }
                        if !ui.show_read && !unread {
                            return None;
                        }
                        let id = r.id_field("actor_id").unwrap_or_default();
                        let actor = Actor {
                            id,
                            agent: self.lookup.users.get(&id).is_some_and(|u| u.is_agent),
                        };
                        let issue = r
                            .id_field("issue_id")
                            .and_then(|i| c.pool.get(ModelKind::Issue, i))
                            .map(|i| IssueFacts {
                                project: i.id_field("project_id"),
                                priority: i.int("priority"),
                                status_kind: i
                                    .id_field("state_id")
                                    .and_then(|s| self.lookup.states.get(&s))
                                    .map_or(model::STATE_BACKLOG, |s| s.kind),
                            });
                        if !ui.filters.matches(r.int("kind"), actor, issue) {
                            return None;
                        }
                        if ui.tab != InboxTab::All {
                            let urgent = issue.is_some_and(|i| i.priority == 1);
                            let rule = &self.settings.prefs.inbox_priority;
                            let first = rule.holds(r.int("kind"), actor.agent, urgent);
                            if first != (ui.tab == InboxTab::Priority) {
                                return None;
                            }
                        }
                    }
                    Some((r.int("created_at"), unread, r.id))
                })
                .collect()
        });
        v.sort_by_key(|x| x.0);
        if !ui.oldest_first {
            v.reverse();
        }
        if ui.unread_first {
            v.sort_by_key(|x| !x.1);
        }
        v.into_iter().map(|x| x.2).collect()
    }

    /// Ask for the comments and reactions that reaction notifications are worded from.
    pub(crate) fn want_reaction_news(&self) {
        let mut issues: Vec<Uuid> = self.sync.read(|c| {
            self.inbox
                .iter()
                .filter_map(|n| c.pool.get(ModelKind::Notification, *n))
                .filter(|n| n.int("kind") == KIND_REACTION)
                .filter_map(|n| n.id_field("issue_id"))
                .collect()
        });
        issues.sort();
        issues.dedup();
        for i in issues {
            self.sync.want(ModelKind::Comment, "issue_id", i);
            self.sync.want(ModelKind::Reaction, "issue_id", i);
        }
    }

    /// Count of notifications before the display / filter options apply.
    pub(super) fn inbox_total(&self) -> usize {
        let me = self.me;
        self.sync.read(|c| {
            c.pool
                .by_index(ModelKind::Notification, "user_id", me)
                .filter(|r| {
                    !self.inbox_ui.archived.contains(&r.id)
                        && r.id_field("issue_id")
                            .is_none_or(|i| !is_trashed(&c.pool, i))
                        && c.pool
                            .get(
                                ModelKind::NotificationState,
                                model::notification_state_id(r.id),
                            )
                            .is_none_or(|s| s.get("archived_at").is_some_and(Value::is_null))
                })
                .count()
        })
    }

    /// Build the row view model for a notification.
    pub(super) fn nrow(&self, nid: Uuid) -> Option<NRow> {
        let l = &self.lookup;
        self.sync.read(|c| {
            let n = c.pool.get(ModelKind::Notification, nid)?;
            let issue = n
                .id_field("issue_id")
                .and_then(|i| c.pool.get(ModelKind::Issue, i));
            let actor_id = n.id_field("actor_id").unwrap_or_default();
            let actor = l.user_name(actor_id);
            let kind = n.int("kind");
            let document = n
                .id_field("issue_id")
                .filter(|_| kind == KIND_DOCUMENT)
                .and_then(|d| c.pool.get(ModelKind::Document, d));
            let title = match issue {
                Some(r) if kind == KIND_REMINDER => r.str("title").to_string(),
                Some(r) => format!("{} {}", l.identifier(r), r.str("title")),
                None => match document {
                    Some(d) if !d.str("title").trim().is_empty() => d.str("title").to_string(),
                    Some(_) => i18n::t(i18n::MAC_LISTS_UNTITLED_DOCUMENT).into(),
                    None => i18n::t(i18n::MAC_LISTS_AN_ISSUE).into(),
                },
            };
            let comment = || {
                issue.and_then(|r| {
                    c.pool
                        .by_index(ModelKind::Comment, "issue_id", r.id)
                        .filter(|cm| cm.id_field("author_id") == Some(actor_id))
                        .max_by_key(|cm| cm.int("created_at"))
                        .map(|cm| match cm.get("body") {
                            Some(Value::Bytes(b)) => crate::data::shown(b).text.clone(),
                            _ => String::new(),
                        })
                })
            };
            let sub = match kind {
                KIND_ASSIGNED => i18n::fill(i18n::t(i18n::MAC_LISTS_ASSIGNED_YOU), "actor", &actor),
                KIND_MENTION => i18n::fill(i18n::t(i18n::MAC_LISTS_MENTIONED_YOU), "actor", &actor),
                KIND_STATUS => {
                    i18n::fill(i18n::t(i18n::MAC_LISTS_STATUS_CHANGED_BY), "actor", &actor)
                }
                KIND_COMMENT => match comment() {
                    Some(t) if !t.is_empty() => i18n::fill(
                        &i18n::fill(i18n::t(i18n::MAC_LISTS_COMMENTED_TEXT), "actor", &actor),
                        "text",
                        t,
                    ),
                    _ => i18n::fill(i18n::t(i18n::MAC_LISTS_COMMENTED), "actor", &actor),
                },
                KIND_REMINDER => i18n::t(i18n::MAC_LISTS_REMINDER_SUB).into(),
                KIND_REACTION => match crate::data::reaction_news(&c.pool, self.me, n) {
                    Some(news) => {
                        let line = news.headline(|u| l.user_name(u));
                        let quoted = news.comment.and_then(|id| {
                            let cm = c.pool.get(ModelKind::Comment, id)?;
                            match cm.get("body") {
                                Some(Value::Bytes(b)) => Some(crate::data::shown(b).text.clone()),
                                _ => None,
                            }
                        });
                        match quoted.filter(|q| !q.is_empty()) {
                            Some(q) => format!("{line}: {q}"),
                            None => line,
                        }
                    }
                    None => i18n::fill(i18n::t(i18n::MAC_LISTS_REACTED), "actor", &actor),
                },
                KIND_DOCUMENT => i18n::fill(
                    i18n::t(i18n::MAC_LISTS_CHANGED_OR_COMMENTED),
                    "actor",
                    &actor,
                ),
                _ => i18n::fill(i18n::t(i18n::MAC_LISTS_COMPLETED_BY), "actor", &actor),
            };
            let state = issue
                .and_then(|r| r.id_field("state_id"))
                .and_then(|s| l.states.get(&s))
                .map(|s| (s.kind, s.color));
            Some(NRow {
                id: nid,
                unread: n.get("read_at").is_some_and(Value::is_null),
                kind,
                actor_agent: l.users.get(&actor_id).is_some_and(|u| u.is_agent),
                actor,
                title,
                sub,
                state,
                at: n.int("created_at"),
            })
        })
    }

    /// Issue a notification points at, if any.
    pub(crate) fn inbox_issue_of(&self, nid: Uuid) -> Option<Uuid> {
        self.sync.read(|c| {
            c.pool
                .get(ModelKind::Notification, nid)
                .filter(|r| r.int("kind") != KIND_DOCUMENT)
                .and_then(|r| r.id_field("issue_id"))
        })
    }

    /// Document a notification points at, if any.
    pub(crate) fn inbox_document_of(&self, nid: Uuid) -> Option<Uuid> {
        self.sync.read(|c| {
            c.pool
                .get(ModelKind::Notification, nid)
                .filter(|r| r.int("kind") == KIND_DOCUMENT)
                .and_then(|r| r.id_field("issue_id"))
        })
    }

    /// Dismissed rows that are still fading out go back where they were, inert.
    fn insert_leaving_rows(&mut self, rows: &mut Vec<Item>, ids: &[Uuid], cx: &mut Context<Self>) {
        // A row that is listed again (undo) needs no stand-in.
        self.inbox_ui.leaving.retain(|l| !ids.contains(&l.row.id));
        let mut leaving: Vec<(usize, u64, NRow)> = self
            .inbox_ui
            .leaving
            .iter()
            .map(|l| (l.at, l.generation, l.row.clone()))
            .collect();
        leaving.sort_by_key(|l| l.0);
        for (at, generation, row) in leaving {
            let id = row.id;
            // Past the live rows' indices, so element ids stay unique.
            let element = self.render_inbox_row(ids.len() + at, row, cx);
            let element = ui::motion::collapse_out(
                exit::inert(element, "notif-exit", generation, id),
                (
                    "notif-exit-anim",
                    (id.as_u128() as u64 ^ generation) as usize,
                ),
                px(ROW_H),
            );
            rows.insert(at.min(rows.len()), Item::Shown(element));
        }
    }

    /// The active filters as removable chips under the header.
    fn render_inbox_filter_chips(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let active = self.inbox_ui.filters.active(&self.lookup);
        if active.is_empty() {
            return None;
        }
        let t = theme(cx);
        let chips = active.into_iter().map(|(dim, label)| {
            let said = i18n::fill(
                i18n::t(i18n::MAC_LISTS_REMOVE_FILTER_NAMED),
                "label",
                &label,
            );
            chip_lg(label, t.colors.accent, Some(180.), cx)
                .id(("inbox-filter-chip", dim as usize))
                .pressable(said)
                .cursor_pointer()
                .hover_bg(t.colors.row_hover, px(CHIP_H / 2.))
                .tooltip_with_shortcut(i18n::t(i18n::MAC_LISTS_REMOVE_FILTER), None)
                .child(icon("x", 12., t.colors.text_tertiary))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.inbox_ui.filters.clear(dim);
                    this.rebuild_inbox();
                    cx.notify();
                }))
        });
        Some(
            div()
                .min_h(px(36.))
                .flex_none()
                .px(px(12.))
                .py(px(6.))
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
                .children(chips)
                .into_any_element(),
        )
    }

    // ------------------------------------------------------------------ actions
    /// Index of the selection in the visible list.
    pub(super) fn inbox_pos(&self) -> Option<usize> {
        let s = self.inbox_ui.sel?;
        self.inbox.iter().position(|x| *x == s)
    }

    /// Scroll the least that brings row `i` fully into view.
    pub(super) fn reveal_inbox_row(&self, i: usize) {
        let handle = &self.inbox_ui.scroll;
        let view = match f32::from(handle.bounds().size.height) {
            h if h > 0. => h,
            _ => self.nav.win_h,
        };
        let top = LIST_TOP + i as f32 * ROW_H;
        let offset = handle.offset();
        let at = -f32::from(offset.y);
        let next = if top < at {
            top
        } else if top + ROW_H > at + view {
            top + ROW_H - view
        } else {
            return;
        };
        handle.set_offset(gpui::point(offset.x, px(-next)));
    }

    /// Notification list pane.
    pub(super) fn render_inbox_list(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let ids = self.inbox.clone();
        let total = self.inbox_total();
        let menu = self.inbox_ui.menu;
        let hidden = total.saturating_sub(ids.len());
        // Only the rows the window can show are built; the others keep their room.
        let window = cull::window_of(
            f32::from(self.inbox_ui.scroll.offset().y),
            self.nav.win_h,
            LIST_TOP + ids.len() as f32 * ROW_H + if hidden > 0 { HIDDEN_H } else { 0. },
        );
        let selected = self.inbox_ui.sel;
        let mut rows: Vec<Item> = ids
            .iter()
            .enumerate()
            .filter_map(|(i, n)| {
                // The selected row always exists: screen readers follow it.
                let at = LIST_TOP + i as f32 * ROW_H;
                if selected != Some(*n) && !cull::shows(&window, at, ROW_H) {
                    return Some(Item::Skipped(ROW_H));
                }
                let row = self.nrow(*n)?;
                Some(Item::Shown(self.render_inbox_row(i, row, cx)))
            })
            .collect();
        self.insert_leaving_rows(&mut rows, &ids, cx);
        let chips = self.render_inbox_filter_chips(cx);
        let controls = vec![
            self.hdr_btn(
                "inbox-filter",
                "list-filter",
                matches!(menu, Some(InboxMenu::Filter | InboxMenu::FilterBy(_))),
                i18n::t(i18n::MAC_LISTS_FILTER_NOTIFICATIONS),
                crate::keymap::shortcut_for("fx::OpenFilter"),
                cx,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.inbox_open_menu(InboxMenu::Filter, cx)
            }))
            .into_any_element(),
            self.hdr_btn(
                "inbox-display",
                "sliders-horizontal",
                menu == Some(InboxMenu::Display),
                i18n::t(i18n::MAC_LISTS_DISPLAY_OPTIONS),
                None,
                cx,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.inbox_open_menu(InboxMenu::Display, cx)
            }))
            .into_any_element(),
            self.hdr_btn(
                "inbox-more",
                "ellipsis",
                menu == Some(InboxMenu::Ellipsis),
                i18n::t(i18n::MAC_LISTS_INBOX_OPTIONS),
                None,
                cx,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.inbox_open_menu(InboxMenu::Ellipsis, cx)
            }))
            .into_any_element(),
        ];
        let title = div()
            .h(px(metrics::BAR_H))
            .flex_none()
            .pl(px(metrics::BAR_PAD + 12.))
            .pr(px(metrics::BAR_PAD))
            .flex()
            .items_center()
            .gap(px(4.))
            .border_b_1()
            .border_color(t.colors.border_subtle)
            .font_weight(gpui::FontWeight(500.))
            .child(i18n::t(i18n::MAC_LISTS_INBOX))
            .child(div().flex_1())
            .children(controls);
        let header = self.render_inbox_tabs(vec![], cx);
        let body: AnyElement = if rows.is_empty() {
            let (title, text) = if total == 0 {
                (
                    i18n::t(i18n::MAC_LISTS_NO_NOTIFICATIONS),
                    i18n::t(i18n::MAC_LISTS_INBOX_EMPTY_HINT),
                )
            } else {
                (
                    i18n::t(i18n::MAC_LISTS_NOTHING_TO_SHOW),
                    i18n::t(i18n::MAC_LISTS_INBOX_HIDDEN_HINT),
                )
            };
            let art = if total == 0 {
                empty_states::Art::Inbox
            } else {
                empty_states::Art::Filter
            };
            empty_states::empty_block(art, title, Some(text.into()), vec![], false, cx)
        } else {
            div()
                .id("inbox-rows")
                .children(lq_container("inbox-list"))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.inbox_ui.scroll)
                .px(px(4.))
                .pt(px(LIST_TOP))
                .flex()
                .flex_col()
                .children(cull::spaced(rows, 0.))
                .when(hidden > 0, |d| {
                    d.child(
                        div()
                            .h(px(HIDDEN_H))
                            .px(px(8.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child(match hidden {
                                1 => i18n::t(i18n::MAC_LISTS_ONE_HIDDEN).to_string(),
                                n => i18n::fill(i18n::t(i18n::MAC_LISTS_N_HIDDEN), "n", n),
                            })
                            .child(
                                div()
                                    .id("inbox-clear")
                                    .pressable(i18n::t(i18n::MAC_LISTS_CLEAR))
                                    .cursor_pointer()
                                    .text_color(t.colors.text_secondary)
                                    .hover(|d| d.text_color(t.colors.text))
                                    .child(i18n::t(i18n::MAC_LISTS_CLEAR))
                                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.inbox_ui.filters = InboxFilters::default();
                                        this.inbox_ui.tab = InboxTab::All;
                                        this.inbox_ui.show_snoozed = false;
                                        this.rebuild_inbox();
                                        cx.notify();
                                    })),
                            ),
                    )
                })
                .with_scrollbar_for(&self.inbox_ui.scroll)
                .into_any_element()
        };
        div()
            .map(|d| match self.nav.phone() {
                true => d.w_full(),
                false => d.w(px(LIST_W)),
            })
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(t.colors.border_subtle)
            .child(title)
            .child(header)
            .children(chips)
            .child(body)
            .into_any_element()
    }
}
