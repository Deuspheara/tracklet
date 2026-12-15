//! The Jira import's drawing: its row on the Workspace page, the imports under it and the dialog.
//!
//! Owns: `render_jira_row`, `render_jira_runs`, `render_jira_dialog`.
//! Entry points: the Workspace page and the settings dialog dispatch.
use super::super::*;
use crate::i18n;
use crate::services::api_imports::{ImportRun, RunState};

/// How long ago, in words.
fn when(ms: i64) -> String {
    match crate::data::ago(ms) {
        a if a == i18n::t(i18n::MAC_DATA_NOW) => i18n::t(i18n::MAC_INTEGRATIONS_JUST_NOW).into(),
        a => i18n::fill(i18n::t(i18n::MAC_INTEGRATIONS_AGO), "time", a),
    }
}

/// One past or running import: what it read, how it went and what the server said.
fn run_row(run: &ImportRun, cx: &App) -> AnyElement {
    let t = theme(cx);
    let (word, color) = match run.state {
        RunState::Running => (i18n::MAC_SETTINGS_JIRA_RUNNING, t.colors.text_secondary),
        RunState::Done => (i18n::MAC_SETTINGS_JIRA_DONE, t.colors.text_secondary),
        RunState::Failed => (i18n::MAC_SETTINGS_JIRA_FAILED, t.colors.danger),
    };
    let issues = if run.issues == 1 {
        i18n::MAC_SETTINGS_JIRA_ONE_ISSUE
    } else {
        i18n::MAC_SETTINGS_JIRA_ISSUES
    };
    let source = if run.csv { "CSV" } else { "API" };
    let report = (run.state != RunState::Running).then_some(&run.report);
    div()
        .px(px(12.))
        .py(px(10.))
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(t.text.body)
                .child(
                    div()
                        .font_weight(FontWeight(500.))
                        .text_color(t.colors.text)
                        .child(run.project.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(t.text.small)
                        .text_color(t.colors.text_tertiary)
                        .child(format!("{source} · {}", when(run.created_at))),
                )
                .child(
                    div()
                        .text_size(t.text.small)
                        .text_color(t.colors.text_tertiary)
                        .child(i18n::fill(i18n::t(issues), "count", run.issues)),
                )
                .child(div().text_color(color).child(i18n::t(word))),
        )
        .children(report.into_iter().flatten().map(|line| {
            div()
                .text_size(t.text.small)
                .line_height(px(18.))
                .text_color(t.colors.text_secondary)
                .child(line.clone())
        }))
        .into_any_element()
}

impl Tracklet {
    /// The "Import from Jira" row of the Workspace page (admins start it).
    pub(crate) fn render_jira_row(&mut self, am_admin: bool, cx: &mut Context<Self>) -> Div {
        let open = button(
            "ws-jira",
            i18n::t(i18n::MAC_SETTINGS_JIRA_OPEN),
            BtnKind::Secondary,
            !am_admin,
            cx,
        )
        .when(am_admin, |d| {
            d.on_click(
                cx.listener(|this, _: &ClickEvent, window, cx| this.open_jira_dialog(window, cx)),
            )
        });
        setting_row(
            i18n::t(i18n::MAC_SETTINGS_JIRA_ROW),
            Some(i18n::t(i18n::MAC_SETTINGS_JIRA_ROW_HINT)),
            open.into_any_element(),
            cx,
        )
    }

    /// The imports made so far, with loading and failure; nothing when there are none.
    pub(crate) fn render_jira_runs(&mut self, cx: &mut Context<Self>) -> Div {
        let status = self.render_remote_status(
            &self.settings.jira.runs,
            i18n::t(i18n::MAC_SETTINGS_JIRA_RUNS),
            SettingsPage::Workspace,
            cx,
        );
        let rows: Vec<AnyElement> = self
            .settings
            .jira
            .runs
            .items
            .iter()
            .map(|r| run_row(r, cx))
            .collect();
        div()
            .children((!rows.is_empty()).then(|| card(rows, cx).mt(px(12.))))
            .children(status)
    }

    /// The dialog: a project, then either a site with a token or Jira's CSV export.
    pub(crate) fn render_jira_dialog(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let error = self.settings.error.clone();
        let busy = self.settings.busy;
        let jira = &self.settings.jira;
        let has = |f: &Field| !Self::jira_typed(f, cx).is_empty();
        let has_key = has(&jira.key);
        let ready = has_key && has(&jira.site) && has(&jira.token);
        let note = |text: &'static str| {
            div()
                .text_size(t.text.small)
                .line_height(px(18.))
                .text_color(t.colors.text_tertiary)
                .child(text)
        };
        let fields: Vec<AnyElement> = [
            (
                "jira-field-key",
                i18n::MAC_SETTINGS_JIRA_KEY,
                i18n::MAC_SETTINGS_JIRA_KEY_HINT,
                &jira.key,
            ),
            (
                "jira-field-site",
                i18n::MAC_SETTINGS_JIRA_SITE,
                i18n::MAC_SETTINGS_JIRA_SITE_HINT,
                &jira.site,
            ),
            (
                "jira-field-email",
                i18n::MAC_SETTINGS_JIRA_EMAIL,
                i18n::MAC_SETTINGS_JIRA_EMAIL_HINT,
                &jira.email,
            ),
            (
                "jira-field-token",
                i18n::MAC_SETTINGS_JIRA_TOKEN,
                i18n::MAC_SETTINGS_JIRA_TOKEN_HINT,
                &jira.token,
            ),
        ]
        .into_iter()
        .map(|(id, label, hint, field)| {
            div()
                .mt(px(12.))
                .child(label_text(i18n::t(label), cx))
                .child(text_field(
                    id,
                    field.focused,
                    &field.input,
                    None,
                    None,
                    FieldState {
                        error: false,
                        disabled: busy,
                    },
                    None,
                    cx,
                ))
                .child(note(i18n::t(hint)).mt(px(4.)))
                .into_any_element()
        })
        .collect();
        let csv = button(
            "jira-csv",
            i18n::t(i18n::MAC_SETTINGS_JIRA_CSV),
            BtnKind::Secondary,
            busy || !has_key,
            cx,
        )
        .when(has_key && !busy, |d| {
            d.on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.choose_jira_csv(cx)))
        });
        let close = self.render_dialog_close_button(cx);
        dialog_card(520., i18n::t(i18n::MAC_SETTINGS_JIRA_TITLE), close, cx)
            .child(
                div()
                    .p(px(20.))
                    .pt(px(8.))
                    .child(note(i18n::t(i18n::MAC_SETTINGS_JIRA_DESCRIPTION)))
                    .children(fields)
                    .child(note(i18n::t(i18n::MAC_SETTINGS_JIRA_CSV_HINT)).mt(px(16.)))
                    .children(error.map(|e| field_error(e, cx)))
                    .child(self.render_dialog_footer(
                        Some(csv.into_any_element()),
                        i18n::t(i18n::MAC_SETTINGS_JIRA_START),
                        BtnKind::Primary,
                        !ready,
                        cx,
                    )),
            )
            .into_any_element()
    }
}
