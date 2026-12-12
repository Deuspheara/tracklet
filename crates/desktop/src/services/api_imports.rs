//! Imports from Jira (`crates/server/src/import/runs.rs`): starting one and listing how they went.
//!
//! Owns: `ImportRun`, `RunState`, `JiraSource` and the matching `ApiClient` methods. A Jira token
//! goes out in the request that starts an import and is kept nowhere.
//! Not allowed: rendering.
use crate::api_client::ApiClient;
use reqwest::Method;
use serde_json::{Value, json};
use std::future::Future;
use std::time::Duration;

/// How far an import is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunState {
    Running,
    Done,
    Failed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportRun {
    /// Read from a CSV export rather than from Jira's API.
    pub csv: bool,
    pub project: String,
    pub state: RunState,
    pub issues: i64,
    /// What the server has to say about it, line by line.
    pub report: Vec<String>,
    /// Unix ms.
    pub created_at: i64,
}

/// Where an import reads from.
#[derive(Clone)]
pub enum JiraSource {
    Api {
        site: String,
        email: String,
        token: String,
    },
    Csv(String),
}

fn parse_run(v: &Value) -> Option<ImportRun> {
    Some(ImportRun {
        csv: v["source"].as_str()? == "jira_csv",
        project: v["project"].as_str()?.into(),
        state: match v["state"].as_str()? {
            "running" => RunState::Running,
            "done" => RunState::Done,
            _ => RunState::Failed,
        },
        issues: v["issues"].as_i64().unwrap_or_default(),
        report: v["report"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|l| l.as_str().map(Into::into))
                    .collect()
            })
            .unwrap_or_default(),
        created_at: v["created_at"].as_i64().unwrap_or_default(),
    })
}

fn request_body(project: String, source: JiraSource) -> Value {
    match source {
        JiraSource::Api { site, email, token } => {
            let mut body = json!({ "project": project, "site": site, "token": token });
            // No address: a Data Center access token stands alone.
            if !email.is_empty() {
                body["email"] = email.into();
            }
            body
        }
        JiraSource::Csv(csv) => json!({ "project": project, "csv": csv }),
    }
}

impl ApiClient {
    /// `GET /workspaces/{id}/imports` (admins).
    pub fn imports(&self) -> impl Future<Output = Result<Vec<ImportRun>, String>> + use<> {
        let me = self.clone();
        async move {
            let path = format!("/workspaces/{}/imports", me.workspace);
            let j = me.call(Method::GET, path, None).await?;
            Ok(j["runs"]
                .as_array()
                .map(|a| a.iter().filter_map(parse_run).collect())
                .unwrap_or_default())
        }
    }

    /// `POST /workspaces/{id}/imports/jira`: the server runs it; `imports` says how it goes.
    pub fn start_jira_import(
        &self,
        project: String,
        source: JiraSource,
    ) -> impl Future<Output = Result<(), String>> + use<> {
        let me = self.clone();
        async move {
            let path = format!("/workspaces/{}/imports/jira", me.workspace);
            // A large export takes a while to send.
            let wait = Duration::from_secs(120);
            me.call_within(
                wait,
                Method::POST,
                path,
                Some(request_body(project, source)),
            )
            .await
            .map(|_| ())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_is_read_and_an_empty_email_is_not_sent() {
        let run = parse_run(&json!({
            "source": "jira_csv", "project": "ENG", "state": "failed", "issues": 3,
            "report": ["line"], "created_at": 5, "finished_at": null,
        }))
        .unwrap();
        assert!(run.csv && run.state == RunState::Failed);
        assert_eq!((run.issues, run.report.len()), (3, 1));
        let body = request_body(
            "ENG".into(),
            JiraSource::Api {
                site: "https://acme.atlassian.net".into(),
                email: String::new(),
                token: "t".into(),
            },
        );
        assert!(body.get("email").is_none());
    }
}
