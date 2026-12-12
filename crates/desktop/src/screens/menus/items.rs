//! Context menu content: which entries (and submenu pages) the menu shows for the target issues.
//!
//! Owns: `context_menu_entries` (root, status, assign, priority, labels, project, cycle, due, copy pages).
//! Entry points: `context_menu_entries` (called by `filters::menu_entries`, also used by the bulk bar).
//! Depends on: `filters::{Entry, Act, Lead}`, `CtxAct`, `Fact`.
use super::*;
use crate::i18n;

impl Tracklet {
    /// Entries of one menu level for `targets`; check marks reflect the facts of all targets.
    pub(crate) fn context_menu_entries(
        &self,
        targets: &[Uuid],
        level: usize,
        m: &Menu,
        cx: &App,
    ) -> Vec<Entry> {
        let t = theme(cx);
        let l = &self.lookup;
        let n = targets.len();
        if level == 0 {
            let mut v = vec![];
            if n > 1 {
                v.push(Entry::header(i18n::fill(
                    i18n::t(i18n::MAC_SHELL_ISSUES_SELECTED),
                    "count",
                    n,
                )));
            }
            v.push(
                Entry::new(i18n::t(i18n::MAC_SHELL_STATUS), Act::Open(Sub::Status))
                    .lead(Lead::Icon("status-progress"))
                    .key("S")
                    .caret(),
            );
            v.push(
                Entry::new(i18n::t(i18n::MAC_SHELL_ASSIGN), Act::Open(Sub::Assign))
                    .lead(Lead::Icon("circle-user-round"))
                    .key("A")
                    .caret(),
            );
            if self.detail.is_none() {
                v.push(
                    Entry::new(
                        i18n::t(i18n::MAC_SHELL_ASSIGN_TO_ME),
                        Act::Ctx(CtxAct::AssignMe),
                    )
                    .lead(Lead::Icon("user-plus"))
                    .key("I"),
                );
            }
            v.push(
                Entry::new(i18n::t(i18n::MAC_SHELL_PRIORITY), Act::Open(Sub::Priority))
                    .lead(Lead::Icon("priority-high"))
                    .key("P")
                    .caret(),
            );
            v.push(
                Entry::new(i18n::t(i18n::MAC_SHELL_LABELS), Act::Open(Sub::Labels))
                    .lead(Lead::Icon("tag"))
                    .key("L")
                    .caret(),
            );
            let facts = self.target_facts(targets);
            let all_archived = !facts.is_empty() && facts.iter().all(|f| f.archived);
            let any_parent = facts.iter().any(|f| f.parent.is_some());
            let pick = |label: &str, p: PickerKind, icon: &'static str, key: &str| {
                let e = Entry::new(label, Act::Ctx(CtxAct::OpenPicker(p))).lead(Lead::Icon(icon));
                if key.is_empty() { e } else { e.key(key) }
            };
            let in_detail = self.detail.is_some();
            v.push(pick(
                i18n::t(i18n::MAC_SHELL_SET_DUE_DATE),
                PickerKind::Due,
                "calendar",
                "D",
            ));
            v.push(pick(
                i18n::t(i18n::MAC_SHELL_MAKE_RECURRING),
                PickerKind::Recurrence,
                "repeat",
                "",
            ));
            v.push(pick(
                i18n::t(i18n::MAC_SHELL_REMIND_ME),
                PickerKind::Reminder,
                "clock",
                "",
            ));
            v.push(pick(
                i18n::t(i18n::MAC_SHELL_SET_ESTIMATE),
                PickerKind::Estimate,
                "target",
                if in_detail { "E" } else { "⇧E" },
            ));
            v.push(
                Entry::new(
                    i18n::t(i18n::MAC_SHELL_ADD_TO_PROJECT),
                    Act::Open(Sub::Project),
                )
                .lead(Lead::Icon("box"))
                .caret(),
            );
            v.push(
                Entry::new(i18n::t(i18n::MAC_SHELL_CYCLE), Act::Open(Sub::Cycle))
                    .lead(Lead::Icon("refresh-cw"))
                    .caret(),
            );
            if n == 1 {
                if any_parent {
                    v.push(
                        Entry::new(
                            i18n::t(i18n::MAC_SHELL_REMOVE_PARENT),
                            Act::Ctx(CtxAct::SetParent(None)),
                        )
                        .lead(Lead::Icon("x")),
                    );
                }
                // Reachable from the detail pane itself (⇧C, R), so only list menus spend rows on them.
                if !in_detail {
                    v.push(
                        Entry::new(
                            i18n::t(i18n::MAC_SHELL_ADD_SUB_ISSUE),
                            Act::Ctx(CtxAct::AddSubIssue),
                        )
                        .lead(Lead::Icon("plus"))
                        .key("⇧C"),
                    );
                    v.push(pick(
                        i18n::t(i18n::MAC_SHELL_ADD_RELATION),
                        PickerKind::RelationType,
                        "link",
                        "R",
                    ));
                }
            }
            let subscribed = targets.first().is_some_and(|t| self.is_subscribed(*t));
            v.push(
                Entry::new(
                    if subscribed {
                        i18n::t(i18n::MAC_SHELL_UNSUBSCRIBE)
                    } else {
                        i18n::t(i18n::MAC_SHELL_SUBSCRIBE)
                    },
                    Act::Ctx(CtxAct::ToggleSubscribe),
                )
                .lead(Lead::Icon("bell"))
                .key("⇧S")
                .sep(),
            );
            if n == 1 {
                v.push(
                    Entry::new(
                        i18n::t(i18n::MAC_SHELL_DUPLICATE),
                        Act::Ctx(CtxAct::Duplicate),
                    )
                    .lead(Lead::Icon("copy"))
                    .key("⌘⇧D"),
                );
                let starred = targets
                    .first()
                    .is_some_and(|i| self.nav.favorites.contains(FavKind::Issue, *i));
                v.push(
                    Entry::new(
                        if starred {
                            i18n::t(i18n::MAC_SHELL_REMOVE_FROM_FAVORITES)
                        } else {
                            i18n::t(i18n::MAC_SHELL_ADD_TO_FAVORITES)
                        },
                        Act::Ctx(CtxAct::ToggleFavorite),
                    )
                    .lead(Lead::Icon("star")),
                );
                v.push(pick(
                    i18n::t(i18n::MAC_SHELL_MOVE_TO_TEAM),
                    PickerKind::Team,
                    "layers",
                    "",
                ));
                v.push(
                    Entry::new(i18n::t(i18n::MAC_SHELL_COPY), Act::Open(Sub::Copy))
                        .lead(Lead::Icon("link"))
                        .caret(),
                );
                if !in_detail {
                    v.push(
                        Entry::new(i18n::t(i18n::MAC_SHELL_OPEN_ISSUE), Act::Ctx(CtxAct::Open))
                            .lead(Lead::Icon("corner-down-right"))
                            .key("↵"),
                    );
                }
            }
            let a = if all_archived {
                Entry::new(
                    i18n::t(i18n::MAC_SHELL_UNARCHIVE),
                    Act::Ctx(CtxAct::Unarchive),
                )
                .lead(Lead::Icon("archive-restore"))
            } else {
                Entry::new(i18n::t(i18n::MAC_SHELL_ARCHIVE), Act::Ctx(CtxAct::Archive))
                    .lead(Lead::Icon("archive"))
            };
            let a = if in_detail { a } else { a.key("E") };
            v.push(a.sep());
            v.push(
                Entry::new(
                    i18n::t(i18n::MAC_SHELL_EXPORT_AS_CSV),
                    Act::Ctx(CtxAct::Export),
                )
                .lead(Lead::Icon("arrow-up")),
            );
            if self.may_delete_issues(targets) {
                v.push(
                    Entry::new(i18n::t(i18n::MAC_SHELL_DELETE2), Act::Ctx(CtxAct::Delete))
                        .lead(Lead::Icon("trash-2"))
                        .key("⌘⌫")
                        .danger(),
                );
            }
            return v;
        }
        let facts = self.target_facts(targets);
        let all = |f: &dyn Fn(&Fact) -> bool| !facts.is_empty() && facts.iter().all(f);
        let q = m.q[1].to_lowercase();
        let keep = |e: &Entry| q.is_empty() || e.label.to_lowercase().contains(&q);
        let team = facts.first().and_then(|f| f.team);
        let es: Vec<Entry> = match m.sub {
            Some(Sub::Status) => team
                .and_then(|tm| l.states_by_team.get(&tm))
                .into_iter()
                .flatten()
                .enumerate()
                .filter_map(|(i, sid)| l.states.get(sid).map(|s| (i, s)))
                .map(|(i, s)| {
                    Entry::new(s.name.clone(), Act::Ctx(CtxAct::Status(s.id)))
                        .lead(Lead::Status(
                            s.kind,
                            if s.kind == 1 {
                                t.colors.text_tertiary
                            } else {
                                s.color
                            },
                        ))
                        .key(&(i + 1).to_string())
                        .mark(all(&|f| f.state == Some(s.id)))
                })
                .collect(),
            Some(Sub::Assign) => {
                let mut v = vec![
                    Entry::new(
                        i18n::t(i18n::MAC_SHELL_NO_ASSIGNEE),
                        Act::Ctx(CtxAct::Assign(None)),
                    )
                    .lead(Lead::Icon("circle-user-round"))
                    .key("0")
                    .mark(all(&|f| f.assignee.is_none())),
                ];
                v.push(
                    Entry::new(
                        i18n::t(i18n::MAC_SHELL_ME),
                        Act::Ctx(CtxAct::Assign(Some(l.me))),
                    )
                    .lead(Lead::Avatar(l.user_name(l.me), false))
                    .mark(all(&|f| f.assignee == Some(l.me))),
                );
                let mut us: Vec<_> = l.members().filter(|u| u.id != l.me).collect();
                us.sort_by(|a, b| {
                    (a.is_agent, a.name.to_lowercase()).cmp(&(b.is_agent, b.name.to_lowercase()))
                });
                v.extend(us.into_iter().map(|u| {
                    Entry::new(u.name.clone(), Act::Ctx(CtxAct::Assign(Some(u.id))))
                        .lead(Lead::Avatar(u.name.clone(), u.is_agent))
                        .mark(all(&|f| f.assignee == Some(u.id)))
                }));
                v
            }
            Some(Sub::Priority) => (0..=4)
                .map(|p| {
                    Entry::new(
                        crate::data::priority_label(p),
                        Act::Ctx(CtxAct::Priority(p)),
                    )
                    .lead(Lead::Prio(p))
                    .key(&p.to_string())
                    .mark(all(&|f| f.priority == p))
                })
                .collect(),
            Some(Sub::Labels) => {
                let mut ls: Vec<_> = l.labels.values().collect();
                ls.sort_by_key(|x| x.name.to_lowercase());
                ls.into_iter()
                    .map(|x| {
                        Entry::new(x.name.clone(), Act::Ctx(CtxAct::Label(x.id)))
                            .lead(Lead::Dot(x.color))
                            .check(all(&|f| f.labels.contains(&x.id)))
                    })
                    .collect()
            }
            Some(Sub::Project) => {
                let mut v = vec![
                    Entry::new(
                        i18n::t(i18n::MAC_SHELL_NO_PROJECT),
                        Act::Ctx(CtxAct::Project(None)),
                    )
                    .lead(Lead::Icon("box"))
                    .mark(all(&|f| f.project.is_none())),
                ];
                v.extend(l.projects.iter().map(|p| {
                    Entry::new(p.name.clone(), Act::Ctx(CtxAct::Project(Some(p.id))))
                        .lead(Lead::Icon("box"))
                        .mark(all(&|f| f.project == Some(p.id)))
                }));
                v
            }
            Some(Sub::Cycle) => {
                let mut v = vec![
                    Entry::new(
                        i18n::t(i18n::MAC_SHELL_NO_CYCLE),
                        Act::Ctx(CtxAct::Cycle(None)),
                    )
                    .lead(Lead::Icon("refresh-cw"))
                    .mark(all(&|f| f.cycle.is_none())),
                ];
                v.extend(
                    l.listed_cycles()
                        .rev()
                        .filter(|c| Some(c.team) == team)
                        .map(|c| {
                            Entry::new(c.name.clone(), Act::Ctx(CtxAct::Cycle(Some(c.id))))
                                .lead(Lead::Icon("refresh-cw"))
                                .mark(all(&|f| f.cycle == Some(c.id)))
                        }),
                );
                v
            }
            Some(Sub::Copy) => vec![
                Entry::new(i18n::t(i18n::MAC_SHELL_COPY_ID), Act::Ctx(CtxAct::CopyId))
                    .lead(Lead::Icon("hash"))
                    .key("⌘⇧C"),
                Entry::new(i18n::t(i18n::MAC_SHELL_COPY_URL), Act::Ctx(CtxAct::CopyUrl))
                    .lead(Lead::Icon("link"))
                    .key("⌘⌥L"),
                Entry::new(
                    i18n::t(i18n::MAC_SHELL_COPY_GIT_BRANCH_NAME),
                    Act::Ctx(CtxAct::CopyBranch),
                )
                .lead(Lead::Icon("git-branch"))
                .key("⇧⌘."),
                Entry::new(
                    i18n::t(i18n::MAC_SHELL_COPY_TITLE),
                    Act::Ctx(CtxAct::CopyTitle),
                )
                .lead(Lead::Icon("file-text")),
            ],
            _ => vec![],
        };
        let mut es: Vec<Entry> = es.into_iter().filter(keep).collect();
        if !q.is_empty() {
            es.iter_mut().for_each(Entry::drop_number);
        }
        es
    }
}
