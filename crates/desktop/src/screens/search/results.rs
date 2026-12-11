//! Search results: hit lookup, result rows, highlighting and selection.
//! Owns: `search_run`, `search_refresh`, `search_want_comments`, `search_hits`,
//! `matching_documents`, `render_search_row`, `search_open_hit`, `search_move`.
//! Comments are loaded issue by issue, so opening the page asks for all those not yet here (once:
//! the local store keeps them); results fill in as they arrive and work offline afterwards.
//! Depends on: `query_parser`, `state::Hit`.
use super::*;
use crate::app::RevealSource;
use crate::data::{DocRow, documents_in};
use crate::i18n;
use gpui::SharedString;
use std::collections::{HashMap, HashSet};
use sync_client::Pool;
use ui::HoverRowExt as _;

impl Tracklet {
    /// Recompute the hit list from the input (instant, on the UI thread: FTS5 answers in < 1 ms).
    pub(crate) fn search_run(&mut self, cx: &mut Context<Self>) {
        let q = self.search.input.read(cx).text().trim().to_string();
        (self.search.hits, self.search.snippets) = self.search_hits(&q);
        self.search.sel = 0;
        self.search.nav = false;
        cx.notify();
    }

    /// New data under the same query: keep the highlighted result.
    pub(crate) fn search_refresh(&mut self, cx: &mut Context<Self>) {
        let held = self.search.hits.get(self.search.sel).copied();
        let q = self.search.input.read(cx).text().trim().to_string();
        (self.search.hits, self.search.snippets) = self.search_hits(&q);
        self.search.sel = held
            .and_then(|h| self.search.hits.iter().position(|x| *x == h))
            .unwrap_or(0);
        cx.notify();
    }

    /// Ask for the comments of every issue (those already loaded are not asked for again).
    pub(crate) fn search_want_comments(&self) {
        let issues: Vec<Uuid> = self
            .sync
            .read(|c| c.pool.all(ModelKind::Issue).map(|r| r.id).collect());
        for id in issues {
            self.sync.want(ModelKind::Comment, "issue_id", id);
        }
    }

    fn search_hits(&self, q: &str) -> (Vec<Hit>, HashMap<Uuid, SharedString>) {
        let mut snippets = HashMap::new();
        if q.is_empty() {
            return (vec![], snippets);
        }
        let p = parse_query(q);
        let l = self.lookup.clone();
        let want_issues = matches!(self.search.tab, SearchTab::All | SearchTab::Issues);
        let want_projects = matches!(self.search.tab, SearchTab::All | SearchTab::Projects);
        let mut hits: Vec<Hit> = vec![];
        if want_issues {
            let mut ids: Vec<Uuid> = vec![];
            if let Some((key, n)) = id_query(&p.text) {
                let exact: Vec<Uuid> = self.sync.read(|c| {
                    c.pool
                        .all(ModelKind::Issue)
                        .filter(|r| r.int("number") == n)
                        .filter(|r| {
                            key.as_ref().is_none_or(|k| {
                                r.id_field("team_id")
                                    .and_then(|t| l.team(t))
                                    .is_some_and(|t| t.key.eq_ignore_ascii_case(k))
                            })
                        })
                        .map(|r| r.id)
                        .collect()
                });
                ids.extend(exact);
            }
            if !p.text.is_empty() {
                let mut store = self.store.clone();
                if let Ok(found) = store.search(&p.text, MAX_HITS) {
                    for id in found {
                        if !ids.contains(&id) {
                            ids.push(id);
                        }
                    }
                }
            } else if p.has_ops() {
                let all: Vec<Uuid> = self
                    .sync
                    .read(|c| c.pool.all(ModelKind::Issue).map(|r| r.id).collect());
                ids = all;
            }
            self.sync
                .read(|c| ids.retain(|id| !is_trashed(&c.pool, *id)));
            if p.has_ops() {
                let me = self.me;
                ids = self.sync.read(|c| {
                    ids.into_iter()
                        .filter(|id| {
                            let Some(r) = c.pool.get(ModelKind::Issue, *id) else {
                                return false;
                            };
                            op_matches(&p, r, &l, me)
                        })
                        .collect()
                });
            }
            ids.truncate(MAX_HITS);
            let mut seen: HashSet<Uuid> = ids.iter().copied().collect();
            hits.extend(ids.into_iter().map(Hit::Issue));
            let found = match p.text.is_empty() || hits.len() >= MAX_HITS {
                true => vec![],
                false => self
                    .store
                    .clone()
                    .search_comments(&p.text, MAX_HITS)
                    .unwrap_or_default(),
            };
            // One result per issue, and only for issues the other matches did not give.
            self.sync.read(|c| {
                for hit in found {
                    let Some(issue) = live_issue(&c.pool, hit.issue) else {
                        continue;
                    };
                    let wanted = !p.has_ops() || op_matches(&p, issue, &l, self.me);
                    if wanted && hits.len() < MAX_HITS && seen.insert(hit.issue) {
                        snippets.insert(hit.comment, SharedString::from(hit.snippet));
                        hits.push(Hit::Comment(hit.issue, hit.comment));
                    }
                }
            });
        }
        if want_projects && !p.has_ops() && !p.text.is_empty() {
            let needle = p.text.to_lowercase();
            hits.extend(
                l.projects
                    .iter()
                    .filter(|x| x.name.to_lowercase().contains(&needle))
                    .map(|x| Hit::Project(x.id)),
            );
        }
        let want_documents = matches!(self.search.tab, SearchTab::All | SearchTab::Documents);
        if want_documents && !p.has_ops() && !p.text.is_empty() {
            let needle = p.text.to_lowercase();
            for (id, line) in self.sync.read(|c| matching_documents(&c.pool, &needle)) {
                if let Some(line) = line {
                    snippets.insert(id, SharedString::from(line));
                }
                hits.push(Hit::Document(id));
            }
        }
        (hits, snippets)
    }

    /// Navigate to a search hit.
    pub(crate) fn search_open_hit(
        &mut self,
        hit: Hit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let q = self.search.input.read(cx).text().to_string();
        self.search_remember(&q);
        match hit {
            Hit::Issue(id) => self.run_cmd(PaletteCmd::Open(id), window, cx),
            Hit::Comment(issue, comment) => {
                self.run_cmd(PaletteCmd::Open(issue), window, cx);
                self.reveal(issue, RevealSource::Comment(comment), cx);
            }
            Hit::Project(id) => self.set_view(View::Project(id), window, cx),
            Hit::Document(id) => self.set_view(View::Document(id), window, cx),
        }
    }

    /// Move the highlighted hit.
    pub(super) fn search_move(&mut self, d: isize, cx: &mut Context<Self>) {
        let n = self.search.hits.len();
        if n > 0 {
            self.search.sel = (self.search.sel as isize + d).clamp(0, n as isize - 1) as usize;
            self.search.nav = true;
            cx.notify();
        }
    }

    /// What a result is called by assistive technology.
    fn search_hit_name(&self, hit: Hit) -> String {
        let issue = |id| {
            self.sync.read(|c| {
                let r = c.pool.get(ModelKind::Issue, id)?;
                Some(format!("{} {}", self.lookup.identifier(r), r.str("title")))
            })
        };
        match hit {
            Hit::Issue(id) => issue(id),
            Hit::Comment(id, _) => issue(id)
                .map(|name| i18n::fill(i18n::t(i18n::MAC_SEARCH_COMMENT_OF), "name", &name)),
            Hit::Project(id) => self
                .lookup
                .projects
                .iter()
                .find(|p| p.id == id)
                .map(|p| i18n::fill(i18n::t(i18n::MAC_SEARCH_PROJECT_NAMED), "name", &p.name)),
            Hit::Document(id) => self.sync.read(|c| {
                let r = c.pool.get(ModelKind::Document, id)?;
                Some(i18n::fill(
                    i18n::t(i18n::MAC_SEARCH_DOCUMENT_NAMED),
                    "title",
                    DocRow::read(r).title,
                ))
            }),
        }
        .unwrap_or_else(|| i18n::t(i18n::MAC_SEARCH_SEARCH_RESULT).into())
    }

    /// One result row.
    pub(super) fn render_search_row(
        &self,
        i: usize,
        hit: Hit,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let sel = self.search.nav && i == self.search.sel;
        let base = div()
            .id(("search-hit", i))
            .pressable_selected(self.search_hit_name(hit), sel)
            .h(px(42.))
            .flex_none()
            .px(px(16.))
            .flex()
            .items_center()
            .cursor_pointer()
            .when(sel, |d| d.bg(t.colors.row_hover))
            .when(!sel, |d| d.hover_row(cx))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.search_open_hit(hit, window, cx)
            }));
        match hit {
            Hit::Issue(id) | Hit::Comment(id, _) => {
                let said = match hit {
                    Hit::Comment(_, comment) => self.search.snippets.get(&comment).cloned(),
                    _ => None,
                };
                let Some(rd) = self.sync.read(|c| self.row_data(c, id)) else {
                    return base.into_any_element();
                };
                let when = self.sync.read(|c| {
                    c.pool
                        .get(ModelKind::Issue, id)
                        .map_or(0, |r| r.int("updated_at").max(r.int("created_at")))
                });
                base.child(
                    div()
                        .min_w(px(55.))
                        .mr(px(6.))
                        .flex_none()
                        .whitespace_nowrap()
                        .text_size(t.text.small)
                        .text_color(t.colors.text_tertiary)
                        .font_features(ui::tabular_digits())
                        .child(rd.ident.clone()),
                )
                .child(div().flex_none().child(status_icon(rd.kind, rd.color, 14.)))
                // The reference does not mark matches: plain ink, cut with an ellipsis.
                .child(
                    div()
                        .ml(px(9.))
                        .mr(px(9.))
                        .flex_1()
                        .min_w_0()
                        .font_weight(FontWeight(500.))
                        .text_color(t.colors.text_strong)
                        .child(ui::truncate_with_tooltip(
                            ("search-title", i),
                            rd.title.clone(),
                            t.text.body,
                        )),
                )
                .children(said.map(|said| {
                    div()
                        .mr(px(9.))
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(t.text.small)
                        .text_color(t.colors.text_meta)
                        .child(icon("quote", 13., t.colors.text_quaternary))
                        .child(ui::truncate_with_tooltip(
                            ("search-comment", i),
                            said,
                            t.text.small,
                        ))
                }))
                .child(
                    div()
                        .flex_none()
                        .text_size(t.text.small)
                        .text_color(t.colors.text_meta)
                        .child(ago(when)),
                )
                .into_any_element()
            }
            Hit::Project(id) => {
                let Some(p) = self.lookup.projects.iter().find(|p| p.id == id) else {
                    return base.into_any_element();
                };
                let lead = self.sync.read(|c| {
                    c.pool
                        .get(ModelKind::Project, id)
                        .and_then(|r| r.id_field("lead_id"))
                });
                let lead = lead
                    .and_then(|u| self.lookup.users.get(&u))
                    .map(|u| u.name.clone());
                base.child(
                    div()
                        .w(px(55.))
                        .flex_none()
                        .child(ui::project_tile(p.icon, p.color.h, 14.)),
                )
                .child(
                    div()
                        .mr(px(9.))
                        .flex_1()
                        .min_w_0()
                        .font_weight(FontWeight(500.))
                        .text_color(t.colors.text)
                        .child(ui::truncate_with_tooltip(
                            ("search-project", i),
                            p.name.clone(),
                            t.text.body,
                        )),
                )
                .when_some(lead, |d, name| {
                    d.child(
                        div()
                            .flex_none()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_meta)
                            .child(name),
                    )
                })
                .into_any_element()
            }
            Hit::Document(id) => {
                let Some((title, when)) = self.sync.read(|c| {
                    c.pool.get(ModelKind::Document, id).map(|r| {
                        let when = r.int("updated_at").max(r.int("created_at"));
                        (DocRow::read(r).title, when)
                    })
                }) else {
                    return base.into_any_element();
                };
                base.child(div().w(px(55.)).flex_none().child(icon(
                    "file-text",
                    14.,
                    t.colors.text_secondary,
                )))
                .child(
                    div()
                        .mr(px(9.))
                        .flex_1()
                        .min_w_0()
                        .font_weight(FontWeight(500.))
                        .text_color(t.colors.text_strong)
                        .child(ui::truncate_with_tooltip(
                            ("search-document", i),
                            title,
                            t.text.body,
                        )),
                )
                .children(self.search.snippets.get(&id).cloned().map(|said| {
                    div()
                        .mr(px(9.))
                        .flex_1()
                        .min_w_0()
                        .text_size(t.text.small)
                        .text_color(t.colors.text_meta)
                        .child(ui::truncate_with_tooltip(
                            ("search-document-line", i),
                            said,
                            t.text.small,
                        ))
                }))
                .child(
                    div()
                        .flex_none()
                        .text_size(t.text.small)
                        .text_color(t.colors.text_meta)
                        .child(ago(when)),
                )
                .into_any_element()
            }
        }
    }
}

/// Live documents (not templates) whose title or body holds `needle` (lowercase), by title, each
/// with the first body line that holds it.
pub(super) fn matching_documents(pool: &Pool, needle: &str) -> Vec<(Uuid, Option<String>)> {
    documents_in(pool, |d| !d.template)
        .into_iter()
        .filter_map(|d| {
            let body = match pool
                .get(ModelKind::Document, d.id)
                .and_then(|r| r.get("content"))
            {
                Some(Value::Bytes(b)) => richtext::to_plain(b),
                _ => String::new(),
            };
            let line = body
                .lines()
                .find(|l| l.to_lowercase().contains(needle))
                .map(|l| l.trim().to_string());
            (line.is_some() || d.title.to_lowercase().contains(needle)).then_some((d.id, line))
        })
        .take(MAX_HITS)
        .collect()
}
