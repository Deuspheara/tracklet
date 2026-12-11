//! CSV export: what is listed, what is selected or a whole team, to a file the user names.
//! Owns: `impl Tracklet` methods for this concern. Entry points: export_view, export_selection,
//! export_team, export_workspace, export_issues.
//! Invariant: the pool is only read on the UI thread; formatting and writing run in the
//! background.
use crate::app::Tracklet;
use crate::data::{ExportData, View, display_now_ms, is_trashed, iso_date};
use crate::i18n;
#[cfg(not(target_family = "wasm"))]
use crate::services::paths::download_dir;
use gpui::Context;
use model::ModelKind;
#[cfg(not(target_family = "wasm"))]
use std::path::{Path, PathBuf};
use uuid::Uuid;
use web_time::Instant;

/// A file name without separators or control characters.
fn file_name(what: &str) -> String {
    let safe: String = what
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' => '-',
            c if c.is_control() => ' ',
            c => c,
        })
        .take(80)
        .collect();
    let day = iso_date(display_now_ms().div_euclid(86_400_000));
    format!("{} {day}.csv", safe.trim().trim_start_matches('.'))
}

/// `path`, with `.csv` appended when the user typed a name without an extension.
#[cfg(not(target_family = "wasm"))]
fn with_extension(path: &Path) -> PathBuf {
    match path.extension() {
        Some(_) => path.to_path_buf(),
        None => path.with_extension("csv"),
    }
}

impl Tracklet {
    /// Whether the page showing is a list or board of issues.
    pub(crate) fn lists_issues(&self) -> bool {
        matches!(
            self.view,
            View::Team(_)
                | View::Board(_)
                | View::MyIssues
                | View::Project(_)
                | View::Cycle(_)
                | View::Saved(_)
        )
    }

    /// The issues of the current list or board, as filtered and ordered there.
    pub fn export_view(&mut self, cx: &mut Context<Self>) {
        let ids = if self.lists_issues() {
            self.query.ids().to_vec()
        } else {
            vec![]
        };
        let name = self.view_title_pub();
        self.export_issues(ids, &name, cx);
    }

    /// The selected issues, else the open one or the one under the cursor.
    pub fn export_selection(&mut self, cx: &mut Context<Self>) {
        let ids = self.in_list_order(self.targets());
        self.export_issues(ids, i18n::t(i18n::MAC_APP_SELECTED_ISSUES), cx);
    }

    /// `ids` ordered as the list shows them (the rest last).
    pub(crate) fn in_list_order(&self, mut ids: Vec<Uuid>) -> Vec<Uuid> {
        let order = self.query.ids();
        ids.sort_by_key(|id| {
            let at = order.iter().position(|x| x == id);
            (at.unwrap_or(usize::MAX), *id)
        });
        ids
    }

    /// Every issue of `team`, archived ones included, by number.
    pub fn export_team(&mut self, team: Uuid, cx: &mut Context<Self>) {
        let ids = self.team_issue_ids(Some(team));
        let name = self
            .lookup
            .team(team)
            .map_or(i18n::t(i18n::MAC_APP_TEAM).to_string(), |t| {
                i18n::fill(i18n::t(i18n::MAC_APP_ISSUES_OF), "name", &t.name)
            });
        self.export_issues(ids, &name, cx);
    }

    /// Every issue the user can read.
    pub fn export_workspace(&mut self, cx: &mut Context<Self>) {
        let ids = self.team_issue_ids(None);
        let name = i18n::fill(
            i18n::t(i18n::MAC_APP_ISSUES_OF),
            "name",
            &self.lookup.workspace_name,
        );
        self.export_issues(ids, &name, cx);
    }

    fn team_issue_ids(&self, team: Option<Uuid>) -> Vec<Uuid> {
        let mut found: Vec<(Option<Uuid>, i64, Uuid)> = self.sync.read(|c| {
            c.pool
                .all(ModelKind::Issue)
                .filter(|r| team.is_none() || r.id_field("team_id") == team)
                .filter(|r| !is_trashed(&c.pool, r.id))
                .map(|r| (r.id_field("team_id"), r.int("number"), r.id))
                .collect()
        });
        found.sort();
        found.into_iter().map(|f| f.2).collect()
    }

    /// Download `ids` as a CSV file.
    #[cfg(target_family = "wasm")]
    pub fn export_issues(&mut self, ids: Vec<Uuid>, what: &str, cx: &mut Context<Self>) {
        if ids.is_empty() {
            return self.nothing_to_export(cx);
        }
        let lookup = self.lookup.clone();
        let data = self
            .sync
            .read(|c| ExportData::collect(&c.pool, lookup, &ids));
        let (n, name) = (data.issues.len(), file_name(what));
        let saved = crate::platform::download(&name, "text/csv", data.to_csv().as_bytes())
            .map(|()| exported(n, &name));
        self.export_done(saved, cx);
    }

    fn nothing_to_export(&mut self, cx: &mut Context<Self>) {
        self.toasts.push((
            i18n::t(i18n::MAC_APP_THERE_ARE_NO_ISSUES_TO_EXPORT).into(),
            Instant::now(),
        ));
        cx.notify();
    }

    /// Ask where to save, then write `ids` there.
    #[cfg(not(target_family = "wasm"))]
    pub fn export_issues(&mut self, ids: Vec<Uuid>, what: &str, cx: &mut Context<Self>) {
        if ids.is_empty() {
            return self.nothing_to_export(cx);
        }
        let asked = cx.prompt_for_new_path(&download_dir(), Some(&file_name(what)));
        cx.spawn(async move |this, cx| {
            let path = match asked.await {
                Ok(Ok(Some(path))) => with_extension(&path),
                // Cancelled.
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(e)) => {
                    this.update(cx, |t, cx| t.export_done(Err(e.to_string()), cx))
                        .ok();
                    return;
                }
            };
            let Ok(data) = this.update(cx, |t, _| {
                let lookup = t.lookup.clone();
                t.sync.read(|c| ExportData::collect(&c.pool, lookup, &ids))
            }) else {
                return;
            };
            let n = data.issues.len();
            let written = cx
                .background_executor()
                .spawn(async move {
                    std::fs::write(&path, data.to_csv()).map_err(|e| e.to_string())?;
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
                    Ok(exported(n, &name.unwrap_or_default()))
                })
                .await;
            this.update(cx, |t, cx| t.export_done(written, cx)).ok();
        })
        .detach();
    }

    fn export_done(&mut self, result: Result<String, String>, cx: &mut Context<Self>) {
        let message =
            result.unwrap_or_else(|e| i18n::fill(i18n::t(i18n::MAC_APP_EXPORT_FAILED), "error", e));
        self.toasts.push((message, Instant::now()));
        cx.notify();
    }
}

/// "Exported 3 issues to Q3.csv".
fn exported(n: usize, name: &str) -> String {
    let said = match n {
        1 => i18n::t(i18n::MAC_APP_EXPORTED_ONE),
        _ => i18n::t(i18n::MAC_APP_EXPORTED_OTHER),
    };
    i18n::fill(&i18n::fill(said, "count", n), "name", name)
}
