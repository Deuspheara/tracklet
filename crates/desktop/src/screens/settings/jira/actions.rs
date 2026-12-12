//! What the Jira import asks of the server: listing imports, starting one, and looking again
//! while one runs.
//!
//! Owns: `load_jira_runs`, `open_jira_dialog`, `forget_jira_token`, `submit_jira_dialog`,
//! `choose_jira_csv`. Not allowed: rendering.
use super::super::*;
use crate::i18n;
use crate::services::api_imports::{ImportRun, JiraSource, RunState};
use std::time::Duration;

/// How often a running import is looked at again (as the web app does).
const LOOK_AGAIN: Duration = Duration::from_secs(2);
/// The largest CSV export sent (the web app's limit).
const MAX_CSV_BYTES: u64 = 20 * 1024 * 1024;

/// The export as text, refused when it is not a reasonably sized file.
#[cfg(not(target_family = "wasm"))]
fn read_export(path: &std::path::Path) -> Result<String, &'static str> {
    use std::io::Read as _;
    let cannot = i18n::t(i18n::MAC_SETTINGS_JIRA_CANNOT_READ);
    if !std::fs::metadata(path).is_ok_and(|m| m.is_file()) {
        return Err(cannot);
    }
    let mut bytes = vec![];
    std::fs::File::open(path)
        .and_then(|f| f.take(MAX_CSV_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|_| cannot)?;
    export_text(&bytes)
}

fn export_text(bytes: &[u8]) -> Result<String, &'static str> {
    if bytes.len() as u64 > MAX_CSV_BYTES {
        return Err(i18n::t(i18n::MAC_SETTINGS_JIRA_TOO_LARGE));
    }
    Ok(String::from_utf8_lossy(bytes).into_owned())
}

impl Tracklet {
    /// Fetch the workspace's imports.
    pub(crate) fn load_jira_runs(&mut self, cx: &mut Context<Self>) {
        if !self.settings.remote_enabled {
            return;
        }
        let api = self.settings_api();
        let jira = &mut self.settings.jira;
        if jira.of != Some(api.workspace) {
            jira.of = Some(api.workspace);
            jira.runs.clear();
        }
        let seq = jira.runs.begin();
        let fut = api.imports();
        cx.spawn(async move |this, cx| {
            let res: Result<Vec<ImportRun>, String> = fut.await;
            let _ = this.update(cx, |t, cx| {
                t.settings.jira.runs.finish(seq, res);
                t.poll_jira_runs(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// While an import runs and the page is open, look again shortly.
    fn poll_jira_runs(&mut self, cx: &mut Context<Self>) {
        let jira = &mut self.settings.jira;
        let running = jira.runs.items.iter().any(|r| r.state == RunState::Running);
        if jira.polling || !running {
            return;
        }
        jira.polling = true;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LOOK_AGAIN).await;
            let _ = this.update(cx, |t, cx| {
                t.settings.jira.polling = false;
                if t.view == View::Settings(SettingsPage::Workspace) {
                    t.load_jira_runs(cx);
                }
            });
        })
        .detach();
    }

    /// Open the dialog; the project, site and address of last time stay, the token never does.
    pub(crate) fn open_jira_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.forget_jira_token(cx);
        self.settings.error = None;
        self.settings.busy = false;
        self.settings.menu = None;
        self.settings.dialog = Some(Dialog::Jira);
        focus_input(&self.settings.jira.key.input.clone(), window, cx);
        cx.notify();
    }

    /// Empty the token field and stop waiting for what the dialog asked.
    pub(crate) fn forget_jira_token(&mut self, cx: &mut Context<Self>) {
        self.settings.jira.waiting += 1;
        let token = self.settings.jira.token.input.clone();
        token.update(cx, |i, cx| i.set_text("", cx));
    }

    /// What is typed in a field of the dialog, without the blanks around it.
    pub(super) fn jira_typed(field: &Field, cx: &App) -> String {
        field.input.read(cx).text().trim().to_string()
    }

    /// The project key as the server takes it, or `None` after saying it is missing.
    fn jira_project(&mut self, cx: &mut Context<Self>) -> Option<String> {
        let key = Self::jira_typed(&self.settings.jira.key, cx).to_uppercase();
        if key.is_empty() {
            self.settings.error = Some(i18n::t(i18n::MAC_SETTINGS_JIRA_NEED_KEY).into());
            cx.notify();
            return None;
        }
        Some(key)
    }

    /// Start an import with the site and token typed.
    pub(crate) fn submit_jira_dialog(&mut self, cx: &mut Context<Self>) {
        if self.settings.busy {
            return;
        }
        let Some(project) = self.jira_project(cx) else {
            return;
        };
        let jira = &self.settings.jira;
        let site = Self::jira_typed(&jira.site, cx);
        let email = Self::jira_typed(&jira.email, cx);
        let token = Self::jira_typed(&jira.token, cx);
        if site.is_empty() || token.is_empty() {
            self.settings.error = Some(i18n::t(i18n::MAC_SETTINGS_JIRA_NEED_SITE).into());
            return cx.notify();
        }
        self.start_jira(project, JiraSource::Api { site, email, token }, cx);
    }

    fn start_jira(&mut self, project: String, source: JiraSource, cx: &mut Context<Self>) {
        let fut = self.settings_api().start_jira_import(project, source);
        self.settings.busy = true;
        self.settings.error = None;
        self.settings.jira.waiting += 1;
        let ticket = self.settings.jira.waiting;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |t, cx| t.jira_started(ticket, res, cx));
        })
        .detach();
    }

    fn jira_started(&mut self, ticket: u64, res: Result<(), String>, cx: &mut Context<Self>) {
        // The user may have closed the dialog meanwhile.
        let showing = ticket == self.settings.jira.waiting;
        if showing {
            self.settings.busy = false;
        }
        match res {
            Ok(()) => {
                if showing {
                    self.close_settings_dialog(cx);
                }
                self.settings_toast(i18n::t(i18n::MAC_SETTINGS_JIRA_STARTED));
                self.load_jira_runs(cx);
            }
            Err(e) if showing => self.settings.error = Some(e),
            Err(e) => self.settings_toast(e),
        }
        cx.notify();
    }

    /// Send a chosen export, unless the dialog that asked for it is gone.
    fn send_jira_export(
        &mut self,
        ticket: u64,
        export: Result<String, &'static str>,
        cx: &mut Context<Self>,
    ) {
        if ticket != self.settings.jira.waiting || self.settings.dialog != Some(Dialog::Jira) {
            return;
        }
        match export {
            Ok(csv) => {
                if let Some(project) = self.jira_project(cx) {
                    self.start_jira(project, JiraSource::Csv(csv), cx);
                }
            }
            Err(why) => {
                self.settings.error = Some(why.into());
                cx.notify();
            }
        }
    }

    /// Ask for Jira's CSV export with the system's open panel.
    #[cfg(not(target_family = "wasm"))]
    pub(crate) fn choose_jira_csv(&mut self, cx: &mut Context<Self>) {
        if self.settings.busy || self.jira_project(cx).is_none() {
            return;
        }
        let ticket = self.settings.jira.waiting;
        let asked = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(i18n::t(i18n::MAC_SETTINGS_JIRA_START).into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = asked.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let export = cx
                .background_executor()
                .spawn(async move { read_export(&path) })
                .await;
            let _ = this.update(cx, |t, cx| t.send_jira_export(ticket, export, cx));
        })
        .detach();
    }

    /// Ask for Jira's CSV export with the browser's picker.
    #[cfg(target_family = "wasm")]
    pub(crate) fn choose_jira_csv(&mut self, cx: &mut Context<Self>) {
        if self.settings.busy || self.jira_project(cx).is_none() {
            return;
        }
        let ticket = self.settings.jira.waiting;
        let picked = crate::platform::pick_files(".csv,text/csv", false);
        cx.spawn(async move |this, cx| {
            let Some(file) = picked.await.into_iter().next() else {
                return;
            };
            let export = if file.size as u64 > MAX_CSV_BYTES {
                Err(i18n::t(i18n::MAC_SETTINGS_JIRA_TOO_LARGE))
            } else {
                export_text(&file.bytes)
            };
            let _ = this.update(cx, |t, cx| t.send_jira_export(ticket, export, cx));
        })
        .detach();
    }
}
