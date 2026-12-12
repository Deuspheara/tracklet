//! State of the Jira import: what is typed in the dialog and what the server last answered.
//!
//! Owns: `JiraSettings`. Not allowed: rendering or requests (`actions`).
use super::super::{Field, Remote};
use crate::app::Tracklet;
use crate::i18n;
use crate::services::api_imports::ImportRun;
use gpui::{AppContext as _, Context};
use ui::TextInput;
use uuid::Uuid;

pub struct JiraSettings {
    pub key: Field,
    pub site: Field,
    pub email: Field,
    /// Used for one import and emptied: never saved.
    pub token: Field,
    /// Past and running imports of the workspace `of`.
    pub runs: Remote<ImportRun>,
    pub of: Option<Uuid>,
    /// A look at a running import is already due.
    pub polling: bool,
    /// Which request the open dialog waits for; closing the dialog moves it on.
    pub waiting: u64,
}

impl JiraSettings {
    pub fn new(cx: &mut Context<Tracklet>) -> Self {
        let mut field = |placeholder: &str, secret: bool| Field {
            input: cx.new(|cx| {
                let input = TextInput::new(cx, placeholder.to_string(), false).tab_stop();
                if secret { input.secret() } else { input }
            }),
            focused: false,
        };
        let key = field("ENG", false);
        let site = field("https://acme.atlassian.net", false);
        let email = field(i18n::t(i18n::MAC_SETTINGS_JIRA_EMAIL), false);
        let token = field(i18n::t(i18n::MAC_SETTINGS_JIRA_TOKEN), true);
        JiraSettings {
            key,
            site,
            email,
            token,
            runs: Default::default(),
            of: None,
            polling: false,
            waiting: 0,
        }
    }
}
