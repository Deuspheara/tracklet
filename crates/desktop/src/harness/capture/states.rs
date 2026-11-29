//! Per-route capture states: inbox (`selected`, `read-all`, ...), my-issues tabs, filter/menu
//! states and the rich-text issue description.
//!
//! Owns: `inbox_state`, `my_issues_state`, `fx_state`, `rich_state`. Called from `routes`.
//! Not allowed: window creation or saving.
use crate::app::Tracklet;
use gpui::Window;

/// Inbox states, joined with `+`: `selected` (first row), `selected:<n>` (row n), `read-all`,
/// `menu-display`, `menu-filter`, `menu-filter-priority` (its values), `filtered` (two active
/// filters), `menu-snooze`, `deleted` (delete the selected row), `empty` (archive everything),
/// `reactions` (react on the previewed issue and add a comment with its own), `reaction-news`
/// (two people reacted to a comment of mine: the notification, selected).
pub(super) fn inbox_state(
    t: &mut Tracklet,
    state: &str,
    _window: &mut Window,
    cx: &mut gpui::Context<Tracklet>,
) {
    t.rebuild_inbox();
    for part in state.split('+') {
        match part {
            "read-all" => {
                for n in t.inbox.clone() {
                    t.mark_read(n, cx);
                }
            }
            "deleted" => t.delete_notification(cx),
            "scroll-end" => t.inbox_ui.preview_scroll.scroll_to_bottom(),
            "reactions" => react_in_preview(t, cx),
            "reaction-news" => reaction_news(t, cx),
            "empty" => {
                t.inbox_ui.archived.extend(t.inbox.clone());
                t.inbox_ui.sel = None;
                t.rebuild_inbox();
            }
            "menu-display" => t.inbox_ui.menu = Some(crate::screens::InboxMenu::Display),
            "menu-filter" => t.inbox_ui.menu = Some(crate::screens::InboxMenu::Filter),
            "menu-filter-priority" => {
                t.inbox_ui.menu = Some(crate::screens::InboxMenu::FilterBy(
                    crate::screens::FilterDim::Priority,
                ))
            }
            "filtered" => {
                t.inbox_ui.filters.priority = Some(2);
                t.inbox_ui.filters.status = Some(model::STATE_STARTED);
                t.rebuild_inbox();
            }
            "menu-snooze" => t.inbox_ui.menu = Some(crate::screens::InboxMenu::Snooze),
            "priority-tab" => t.set_inbox_tab(crate::data::InboxTab::Priority, cx),
            "priority-rules" => {
                t.set_inbox_tab(crate::data::InboxTab::Priority, cx);
                t.inbox_ui.menu = Some(crate::screens::InboxMenu::Priority);
            }
            "selected" => {
                if let Some(n) = t.inbox.first().copied() {
                    t.select_notification(n, cx);
                }
            }
            p if p.starts_with("selected:") => {
                let i: usize = p[9..].parse().unwrap_or(0);
                if let Some(n) = t.inbox.get(i).copied() {
                    t.select_notification(n, cx);
                }
            }
            _ => {}
        }
    }
}

fn react_in_preview(t: &mut Tracklet, cx: &mut gpui::Context<Tracklet>) {
    let Some(issue) = t.reaction_issue() else {
        return;
    };
    for emoji in ["👍", "🚀"] {
        t.toggle_reaction(issue, None, emoji, cx);
    }
    let body = model::richtext::from_plain("Shipping this on Friday.");
    if let Some(c) = t.add_comment_body(issue, body, None, cx) {
        t.toggle_reaction(issue, Some(c), "🎉", cx);
    }
}

/// What the server writes when two others react to a comment of mine, then select it.
fn reaction_news(t: &mut Tracklet, cx: &mut gpui::Context<Tracklet>) {
    use model::{Entity as _, ModelKind};
    let Some(issue) = t.inbox.first().and_then(|n| t.inbox_issue_of(*n)) else {
        return;
    };
    let body = model::richtext::from_plain("Shipping this on Friday.");
    let Some(comment) = t.add_comment_body(issue, body, None, cx) else {
        return;
    };
    let (team, others) = t.sync.read(|c| {
        let team = c.pool.get(ModelKind::Issue, issue);
        let mut users: Vec<_> = c.pool.all(ModelKind::User).map(|r| r.id).collect();
        users.retain(|u| *u != t.me);
        users.sort();
        (team.and_then(|r| r.id_field("team_id")), users)
    });
    let now = crate::data::display_now_ms();
    let mut ops = vec![];
    for (i, (user, emoji)) in others.iter().zip(["🎉", "👍"]).enumerate() {
        let id = model::reaction_id(*user, issue, Some(comment), emoji);
        let row = model::Reaction {
            id,
            team_id: team.unwrap_or_default(),
            issue_id: issue,
            comment_id: Some(comment),
            user_id: *user,
            emoji: emoji.into(),
            created_at: now - i as i64,
        };
        ops.push(protocol::Op::Insert {
            model: ModelKind::Reaction,
            id,
            fields: row.to_fields(),
        });
    }
    let notice = model::reaction_notification_id(t.me, issue, Some(comment));
    let row = model::Notification {
        id: notice,
        user_id: t.me,
        kind: model::NOTIFICATION_REACTION,
        issue_id: Some(issue),
        actor_id: others.first().copied().unwrap_or_default(),
        read_at: None,
        created_at: now,
    };
    ops.push(protocol::Op::Insert {
        model: ModelKind::Notification,
        id: notice,
        fields: row.to_fields(),
    });
    t.mutate(ops, cx);
    t.select_notification(notice, cx);
}

/// `tab-assigned|created|subscribed|activity`.
pub(super) fn my_issues_state(t: &mut Tracklet, state: &str, cx: &mut gpui::Context<Tracklet>) {
    use crate::screens::MyTab;
    let tab = match state {
        "tab-created" => MyTab::Created,
        "tab-subscribed" => MyTab::Subscribed,
        "tab-activity" => MyTab::Activity,
        _ => MyTab::Assigned,
    };
    t.set_my_tab(tab, cx);
}

/// Filter / display / menu states: `filter-menu`, `filter-submenu`, `filter-chips`,
/// `filter-operator`, `display-open`, `context-menu`, `context-sub`, `bulk-bar`, `peek`.
pub(super) fn fx_state(
    t: &mut Tracklet,
    state: &str,
    window: &mut Window,
    cx: &mut gpui::Context<Tracklet>,
) -> bool {
    use crate::data::{Clause, FilterField, Op, Val};
    use crate::screens::filters::{Menu, MenuKind, Sub};
    let chips = |t: &mut Tracklet, cx: &mut gpui::Context<Tracklet>| {
        let (who, prio, bug) = t.sync.read(|c| {
            c.pool
                .all(model::ModelKind::Issue)
                .find(|r| r.str("title").starts_with("Index the queries"))
                .map(|r| {
                    (
                        r.id_field("assignee_id"),
                        r.int("priority"),
                        r.ids("label_ids").first().copied(),
                    )
                })
                .unwrap_or((None, 2, None))
        });
        t.apply_filter(
            |f, _| {
                f.clauses = vec![
                    Clause::new(
                        FilterField::Assignee,
                        who.map(Val::Id).into_iter().collect(),
                    ),
                    Clause::new(FilterField::Priority, vec![Val::Int(prio)]),
                    Clause {
                        field: FilterField::Label,
                        op: Op::Any,
                        vals: bug.map(Val::Id).into_iter().collect(),
                    },
                ];
            },
            cx,
        );
    };
    match state {
        "filter-menu" => t.open_menu(Menu::new(MenuKind::Filter), window, cx),
        "filter-submenu" => {
            t.open_menu(Menu::new(MenuKind::Filter), window, cx);
            t.open_submenu(Sub::Field(FilterField::Status), false, cx);
        }
        "filter-chips" => chips(t, cx),
        "filter-operator" => {
            chips(t, cx);
            t.open_menu(Menu::new(MenuKind::Operator(1)), window, cx);
        }
        "display-open" => t.open_menu(Menu::new(MenuKind::Display), window, cx),
        "filter-groups" => {
            let one = |field, v| Clause::new(field, vec![v]);
            t.apply_filter(
                |f, _| {
                    let either = crate::data::Filter {
                        any: true,
                        clauses: vec![
                            one(FilterField::Priority, Val::Int(1)),
                            one(FilterField::Relation, Val::Text("blocked".into())),
                        ],
                        ..Default::default()
                    };
                    f.clauses = vec![one(FilterField::Created, Val::Text("1y".into()))];
                    f.groups = vec![either];
                },
                cx,
            );
        }
        "sub-grouping" => {
            t.set_display_opts(|d| d.sub_grouping = crate::data::Grouping::Priority, cx);
        }
        "sub-grouping-display" => {
            t.set_display_opts(|d| d.sub_grouping = crate::data::Grouping::Priority, cx);
            t.open_menu(Menu::new(MenuKind::Display), window, cx);
        }
        "time-in-status" => {
            t.fx.display.ordering = crate::data::OrderBy::TimeInStatus;
            t.fx.display.props.updated = true;
            t.fx.display.props.time_in_status = true;
            let over = Clause::new(FilterField::TimeInStatus, vec![Val::Int(3)]);
            t.apply_filter(|f, _| f.clauses = vec![over], cx);
        }
        "context-menu" | "context-sub" => {
            if let Some(id) = t.current_id() {
                t.open_context_menu(id, gpui::point(gpui::px(520.), gpui::px(260.)), window, cx);
                if state == "context-sub" {
                    t.open_submenu(Sub::Status, false, cx);
                }
            }
        }
        "bulk-bar" => {
            let ids: Vec<_> = t
                .items
                .iter()
                .filter_map(|i| match i {
                    crate::data::Item::Issue(id) => Some(*id),
                    _ => None,
                })
                .take(3)
                .collect();
            t.multi.extend(ids);
        }
        "peek" => t.toggle_peek(window, cx),
        s if t.lists_capture(s, cx) => {}
        _ => return false,
    }
    true
}

/// `--route issue --state rich`: a description exercising every mark and block, written through
/// the real editor pipeline (CRDT update -> pool), plus a collaborator's caret.
pub(super) fn rich_state(t: &mut Tracklet, cx: &mut gpui::Context<Tracklet>) {
    use model::richtext::{Block, Mark, Mention, MentionKind, RichDoc};
    let Some(d) = &mut t.detail else { return };
    let (maya, maya_name) = t
        .lookup
        .users
        .iter()
        .find(|(id, _)| **id != t.me)
        .map(|(id, u)| (*id, u.name.clone()))
        .unwrap_or_default();
    let mut doc = RichDoc::from_snapshot(&d.desc_seen);
    let n = doc.len_chars();
    let mention = format!("@{maya_name}");
    let lines: Vec<(Block, String)> = vec![
        (Block::H1, "Auth rollout plan".into()),
        (
            Block::Paragraph,
            format!(
                "Ship the new sign-in flow behind a flag, follow the design doc, and ask {mention} before enabling auth.v2 for everyone. Old copy stays for now."
            ),
        ),
        (Block::H2, "Steps".into()),
        (Block::Bullet, "Enable the flag for staff".into()),
        (Block::Bullet, "Watch the error budget for a day".into()),
        (Block::Numbered, "Roll out to 10% of workspaces".into()),
        (Block::Numbered, "Roll out to everyone".into()),
        (Block::Todo, "Write the migration note".into()),
        (Block::Done, "Review the design doc".into()),
        (Block::Quote, "Rollouts should be boring.".into()),
        (Block::Code, "flags.enable(\"auth.v2\")".into()),
        (Block::Code, "flags.ramp(10)".into()),
        (Block::Divider, String::new()),
        (Block::H3, "Open question".into()),
        (
            Block::Paragraph,
            "Does the mobile client need the flag too?".into(),
        ),
    ];
    let text = lines
        .iter()
        .map(|(_, l)| l.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let upd = doc.record(|r| {
        r.edit(0, n, &text, None);
        let mut pos = 0;
        for (b, l) in &lines {
            if *b != Block::Paragraph {
                r.set_block(pos, *b);
            }
            pos += l.chars().count() + 1;
        }
        let find = |needle: &str| {
            let b = text.find(needle).unwrap_or(0);
            let c = text[..b].chars().count();
            c..c + needle.chars().count()
        };
        r.format(find("sign-in flow"), &Mark::Bold, true);
        r.format(
            find("design doc,"),
            &Mark::Link("https://example.com/design".into()),
            true,
        );
        r.format(find("auth.v2"), &Mark::Code, true);
        r.format(find("Old copy stays for now."), &Mark::Italic, true);
        r.format(find("Old copy"), &Mark::Strike, true);
        r.format(find("Does the mobile client"), &Mark::Italic, true);
        r.mention(
            find(&mention),
            Mention {
                kind: MentionKind::User,
                id: maya,
            },
        );
    });
    d.desc_pending.push(upd);
    let lay = doc.layout();
    d.rich = doc;
    d.desc.update(cx, |i, cx| {
        i.set_rich_text(&lay.text, lay.runs, lay.blocks, cx)
    });
    let off = text.find("flow behind").map(|p| p + 4).unwrap_or(0);
    d.demo_cursors = Some(vec![ui::input::RemoteCursor {
        offset: off,
        name: if maya_name.is_empty() {
            "Maya".into()
        } else {
            maya_name.split(' ').next().unwrap_or("Maya").to_string()
        },
    }]);
    t.flush_desc(cx);
}
