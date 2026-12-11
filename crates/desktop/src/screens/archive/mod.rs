//! A team's archive: recently deleted issues (restorable for 30 days), archived issues,
//! projects and cycles, each with Restore.
//!
//! Owns: `render_archive_page`, `archive_entries`, `ArchiveEntry`. Entry points:
//! `Tracklet::render_archive_page` for `View::Archive` (`G X`, command menu).
//! Depends on: `data::trash`; restoring is `Tracklet::archive_issues`, `restore_project`
//! (`project_detail`) and `restore_cycle`.
//! Not allowed: deleting anything for good (the server does, after `TRASH_DAYS`).
use super::*;
use crate::i18n;
use crate::screens::empty_states::{Art, empty_block};
use crate::screens::settings::eid;
use gpui::uniform_list;
use std::ops::Range;
use ui::HoverRowExt as _;
use ui::{BtnKind, button};

/// One line of the page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ArchiveEntry {
    Heading(&'static str, usize),
    /// `(issue, when it was deleted)`.
    Deleted(Uuid, i64),
    /// `(issue, when it was archived)`.
    Archived(Uuid, i64),
    /// `(project, when it was archived)`.
    Project(Uuid, i64),
    /// `(cycle, when it was archived)`.
    Cycle(Uuid, i64),
}

const ROW_H: f32 = 40.;

/// A section: its title, its rows as `(time, id)`, and the entry each becomes.
type Section<'a> = (
    &'static str,
    &'a mut Vec<(i64, Uuid)>,
    fn(Uuid, i64) -> ArchiveEntry,
);

impl Tracklet {
    /// What the archive of `team` holds: each section newest first, empty sections left out.
    pub(crate) fn archive_entries(&self, team: Uuid) -> Vec<ArchiveEntry> {
        let (mut deleted, mut archived, mut projects) = self.sync.read(|c| {
            let (mut deleted, mut archived) = (vec![], vec![]);
            for r in c.pool.by_index(ModelKind::Issue, "team_id", team) {
                let mark = c.pool.get(ModelKind::IssueTrash, issue_trash_id(r.id));
                if let Some(mark) = mark {
                    deleted.push((mark.int("deleted_at"), r.id));
                } else if let Some(at) = r.get("archived_at").and_then(Value::as_int) {
                    archived.push((at, r.id));
                }
            }
            // A project belongs to the teams it names; one that names none, to all of them.
            let projects: Vec<(i64, Uuid)> = c
                .pool
                .all(ModelKind::Project)
                .filter_map(|p| Some((p.get("archived_at").and_then(Value::as_int)?, p.id)))
                .filter(|(_, id)| {
                    let mut teams = c.pool.by_index(ModelKind::ProjectTeam, "project_id", *id);
                    match teams.next() {
                        None => true,
                        Some(first) => std::iter::once(first)
                            .chain(teams)
                            .any(|t| t.id_field("team_id") == Some(team)),
                    }
                })
                .collect();
            (deleted, archived, projects)
        });
        let mut cycles: Vec<(i64, Uuid)> = self
            .lookup
            .cycles
            .iter()
            .filter(|c| c.team == team)
            .filter_map(|c| Some((c.archived_at?, c.id)))
            .collect();
        let mut out = vec![];
        let sections: [Section; 4] = [
            (
                i18n::t(i18n::MAC_LISTS_RECENTLY_DELETED),
                &mut deleted,
                ArchiveEntry::Deleted,
            ),
            (
                i18n::t(i18n::MAC_LISTS_ARCHIVED_ISSUES),
                &mut archived,
                ArchiveEntry::Archived,
            ),
            (
                i18n::t(i18n::MAC_LISTS_ARCHIVED_PROJECTS),
                &mut projects,
                ArchiveEntry::Project,
            ),
            (
                i18n::t(i18n::MAC_LISTS_ARCHIVED_CYCLES),
                &mut cycles,
                ArchiveEntry::Cycle,
            ),
        ];
        for (title, rows, entry) in sections {
            if rows.is_empty() {
                continue;
            }
            rows.sort_unstable_by(|a, b| b.cmp(a));
            out.push(ArchiveEntry::Heading(title, rows.len()));
            out.extend(rows.iter().map(|&(at, id)| entry(id, at)));
        }
        out
    }

    pub(crate) fn render_archive_page(&mut self, team: Uuid, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let entries = std::rc::Rc::new(self.archive_entries(team));
        let top = ui::view_bar()
            .px(px(metrics::BAR_PAD + 4.))
            .text_size(t.text.small)
            .text_color(t.colors.text_tertiary)
            .child(i18n::fill(
                i18n::t(i18n::MAC_LISTS_KEPT_DAYS),
                "days",
                TRASH_DAYS,
            ));
        let body = if entries.is_empty() {
            empty_block(
                Art::Issues,
                i18n::t(i18n::MAC_LISTS_NOTHING_ARCHIVED),
                Some(i18n::t(i18n::MAC_LISTS_ARCHIVE_EMPTY_HINT).into()),
                vec![],
                false,
                cx,
            )
        } else {
            let rows = entries.clone();
            let handle = self.archive_scroll.clone();
            let list = uniform_list(
                "archive-list",
                entries.len(),
                cx.processor(move |this, range: Range<usize>, _, cx| {
                    range
                        .filter_map(|i| rows.get(i).map(|e| this.render_archive_entry(*e, cx)))
                        .collect()
                }),
            )
            .track_scroll(&handle)
            .size_full();
            div()
                .flex_1()
                .min_h_0()
                .child(ui::scrollbar_over("archive-scrollbar", list, &handle))
                .into_any_element()
        };
        div()
            .id("archive-page")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(top)
            .child(body)
            .into_any_element()
    }

    fn render_archive_entry(&self, entry: ArchiveEntry, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let now = display_now_ms();
        let line = div()
            .h(px(ROW_H))
            .w_full()
            .px(px(24.))
            .flex()
            .items_center()
            .gap(px(10.))
            .text_size(t.text.body);
        let meta = |text: String| {
            div()
                .flex_none()
                .text_size(t.text.small)
                .text_color(t.colors.text_meta)
                .child(text)
        };
        let name = |text: String| {
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_color(t.colors.text)
                .child(text)
        };
        match entry {
            ArchiveEntry::Heading(title, n) => line
                .relative()
                .child(ui::row_band(cx).bg(t.colors.group_header))
                .text_size(t.text.small)
                .font_weight(FontWeight(500.))
                .text_color(t.colors.text_secondary)
                .child(title)
                .child(
                    div()
                        .text_color(t.colors.text_tertiary)
                        .child(n.to_string()),
                )
                .into_any_element(),
            ArchiveEntry::Deleted(id, at) | ArchiveEntry::Archived(id, at) => {
                let Some(rd) = self.sync.read(|c| self.row_data(c, id)) else {
                    return line.into_any_element();
                };
                let when = match entry {
                    ArchiveEntry::Deleted(..) => {
                        let left = days_left(at, now);
                        let key = if left == 1 {
                            i18n::MAC_LISTS_DELETED_DAY_LEFT
                        } else {
                            i18n::MAC_LISTS_DELETED_DAYS_LEFT
                        };
                        i18n::fill(&i18n::fill(i18n::t(key), "when", ago(at)), "left", left)
                    }
                    _ => i18n::fill(
                        i18n::t(i18n::MAC_LISTS_ARCHIVED_ON),
                        "day",
                        fmt_day(at / 86_400_000),
                    ),
                };
                line.id(eid("archive-row", id))
                    .pressable(format!("{} {}", rd.ident, rd.title))
                    .cursor_pointer()
                    .hover_row(cx)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_detail(id, window, cx)
                    }))
                    .child(
                        div()
                            .w(px(66.))
                            .flex_none()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .font_features(ui::tabular_digits())
                            .child(rd.ident.clone()),
                    )
                    .child(status_icon(rd.kind, rd.color, 14.))
                    .child(name(rd.title.clone()))
                    .child(meta(when))
                    .child(
                        button(
                            eid("archive-restore", id),
                            i18n::t(i18n::MAC_LISTS_RESTORE),
                            BtnKind::Secondary,
                            false,
                            cx,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                this.archive_issues(&[id], true, cx)
                            },
                        )),
                    )
                    .into_any_element()
            }
            ArchiveEntry::Cycle(id, at) => {
                let title = self.lookup.cycles.iter().find(|c| c.id == id).map_or_else(
                    || i18n::t(i18n::MAC_LISTS_CYCLE).to_string(),
                    |c| c.name.clone(),
                );
                let restore = button(
                    eid("archive-restore", id),
                    i18n::t(i18n::MAC_LISTS_RESTORE),
                    BtnKind::Secondary,
                    false,
                    cx,
                )
                .relative()
                .when(ui::probes_enabled(), |d| {
                    d.child(ui::probe(format!("restore-cycle-{id}")))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.restore_cycle(id, cx)
                }));
                line.id(eid("archive-cycle", id))
                    .pressable(title.clone())
                    .cursor_pointer()
                    .hover_row(cx)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.set_view(View::Cycle(id), window, cx)
                    }))
                    .child(div().w(px(66.)).flex_none())
                    .child(icon("refresh-cw", 14., t.colors.text_tertiary))
                    .child(name(title))
                    .child(meta(i18n::fill(
                        i18n::t(i18n::MAC_LISTS_ARCHIVED_ON),
                        "day",
                        fmt_day(at / 86_400_000),
                    )))
                    .child(restore)
                    .into_any_element()
            }
            ArchiveEntry::Project(id, at) => {
                let (title, color) = self.sync.read(|c| {
                    c.pool
                        .get(ModelKind::Project, id)
                        .map(|p| (p.str("name").to_string(), ui::parse_hex(p.str("color"))))
                        .unwrap_or_else(|| {
                            (
                                i18n::t(i18n::MAC_LISTS_PROJECT).into(),
                                t.colors.text_tertiary,
                            )
                        })
                });
                line.child(div().w(px(66.)).flex_none())
                    .child(icon("box", 14., color))
                    .child(name(title))
                    .child(meta(i18n::fill(
                        i18n::t(i18n::MAC_LISTS_ARCHIVED_ON),
                        "day",
                        fmt_day(at / 86_400_000),
                    )))
                    .child(
                        button(
                            eid("archive-restore", id),
                            i18n::t(i18n::MAC_LISTS_RESTORE),
                            BtnKind::Secondary,
                            false,
                            cx,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| this.restore_project(id, cx),
                        )),
                    )
                    .into_any_element()
            }
        }
    }
}
