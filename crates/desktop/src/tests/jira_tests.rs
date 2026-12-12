//! Importing from Jira against a stand-in server: what is sent, that the token
//! is not kept, and that the finished import is listed.
use super::github_tests::wait;
use super::*;
use crate::data::SettingsPage;
use crate::screens::settings::Dialog;
use serde_json::{Value as J, json};
use std::sync::{Arc, Mutex};

const WS: Uuid = Uuid::from_u128(1);

/// The requests seen (`METHOD path body`).
#[derive(Default)]
struct Server {
    seen: Vec<String>,
}

impl Server {
    fn answer(&mut self, method: &str, path: &str, body: &str) -> J {
        self.seen.push(format!("{method} {path} {body}"));
        if method == "POST" {
            return json!({ "id": Uuid::from_u128(7) });
        }
        json!({"runs": [{
            "source": "jira", "project": "ENG", "state": "done", "issues": 2,
            "report": ["All in."], "created_at": 1,
        }]})
    }
}

#[gpui::test]
fn an_import_is_started_and_the_token_forgotten(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let (_fx, view, vcx) = boot(cx);
    let server: Arc<Mutex<Server>> = Default::default();
    let url = super::stand_in::serve(server.clone(), Server::answer);
    view.update_in(vcx, |t, window, cx| {
        t.settings.api = Some(crate::api_client::ApiClient::new(url, "sess", WS));
        t.settings.remote_enabled = true;
        t.open_settings_page(SettingsPage::Workspace, window, cx);
        t.open_jira_dialog(window, cx);
    });

    // Nothing is sent without a project, a site and a token.
    wait(&view, vcx, "the list", |t| t.settings.jira.runs.loaded);
    server.lock().unwrap().seen.clear();
    view.update(vcx, |t, cx| t.submit_settings_dialog(cx));
    view.read_with(vcx, |t, _| assert!(t.settings.error.is_some()));
    assert!(server.lock().unwrap().seen.is_empty());

    view.update(vcx, |t, cx| {
        for (input, text) in [
            (t.settings.jira.key.input.clone(), "eng"),
            (
                t.settings.jira.site.input.clone(),
                "https://acme.atlassian.net",
            ),
            (t.settings.jira.token.input.clone(), "secret-token"),
        ] {
            input.update(cx, |i, cx| i.set_text(text, cx));
        }
        t.submit_settings_dialog(cx);
    });
    wait(&view, vcx, "the import", |t| t.settings.dialog.is_none());
    let sent = server.lock().unwrap().seen[0].clone();
    assert!(
        sent.starts_with(&format!("POST /workspaces/{WS}/imports/jira ")),
        "{sent}"
    );
    assert!(sent.contains("\"project\":\"ENG\""), "{sent}");
    assert!(sent.contains("\"token\":\"secret-token\""), "{sent}");
    assert!(!sent.contains("\"email\""), "{sent}");
    view.read_with(vcx, |t, cx| {
        assert_eq!(t.settings.jira.token.input.read(cx).text(), "");
    });
    wait(&view, vcx, "the finished import", |t| {
        t.settings
            .jira
            .runs
            .items
            .first()
            .is_some_and(|r| r.issues == 2)
    });

    // Closing the dialog forgets a token typed and not sent.
    view.update_in(vcx, |t, window, cx| {
        t.open_jira_dialog(window, cx);
        assert_eq!(t.settings.dialog, Some(Dialog::Jira));
        let token = t.settings.jira.token.input.clone();
        token.update(cx, |i, cx| i.set_text("typed", cx));
        t.close_settings_dialog(cx);
        assert_eq!(token.read(cx).text(), "");
    });
}
