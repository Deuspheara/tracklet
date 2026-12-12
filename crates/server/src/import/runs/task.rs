//! One import from its source to its end: read, apply, record. A task of this server, so the
//! token never leaves its memory.
//!
//! Owns: telling a request's source apart, and the run itself. Not allowed: routes, or storing
//! or logging a credential.
use super::{JiraStart, store};
use crate::import::jira::{self, Credentials, Limits};
use crate::{error::*, state::*};
use std::time::Duration;
use uuid::Uuid;

const TIMEOUT: Duration = Duration::from_secs(60);

/// Where a run reads from.
pub(super) enum Read {
    Api(String, Credentials),
    Csv(String),
}

impl Read {
    /// The `source` a run is recorded under.
    pub(super) fn source(&self) -> &'static str {
        match self {
            Read::Api(..) => "jira",
            Read::Csv(_) => "jira_csv",
        }
    }
}

/// The source a request names: a site and its token, or a CSV export.
pub(super) fn source(b: JiraStart, allow_private: bool) -> ApiResult<Read> {
    match (b.csv, b.site, b.token) {
        (Some(csv), None, None) => Ok(Read::Csv(csv)),
        (None, Some(site), Some(token)) if !token.trim().is_empty() => {
            let credentials = credentials(b.email, token.trim())?;
            // Only the site's origin is kept: addresses are built from it.
            let checked = crate::outgoing::address::check(site.trim(), allow_private)
                .map_err(ApiError::bad)?;
            let origin = checked.origin().ascii_serialization();
            Ok(Read::Api(origin, credentials))
        }
        _ => Err(ApiError::bad(
            "give the site and a token, or Jira's CSV export",
        )),
    }
}

/// Jira Cloud takes an email with the token; without one it is a personal access token.
fn credentials(email: Option<String>, token: &str) -> ApiResult<Credentials> {
    let token = connectors::Secret::new(token);
    Ok(match email.map(|e| e.trim().to_string()) {
        Some(email) if !email.is_empty() => {
            if !email.contains('@') || email.len() > 320 {
                return Err(ApiError::bad("that is not an email address"));
            }
            Credentials::Cloud { email, token }
        }
        _ => Credentials::Bearer(token),
    })
}

/// What a run imports, and for whom.
pub(super) struct Job {
    pub(super) id: Uuid,
    pub(super) workspace: Uuid,
    pub(super) importer: Uuid,
    pub(super) project: String,
    pub(super) read: Read,
}

/// Run `job` to its end and record it.
pub(super) async fn run(st: AppState, job: Job) {
    let (id, ws) = (job.id, job.workspace);
    let (state, issues, report) = import(&st, job).await;
    tracing::info!(%ws, run = %id, state, issues, "import finished");
    let saved = store::finish(&st.pg, id, state, issues, &report).await;
    if let Err(e) = saved {
        tracing::warn!(run = %id, error = %e, "could not record the import's end");
    }
}

/// How the run ended: its state, the issues read and the report.
async fn import(st: &AppState, job: Job) -> (&'static str, i32, Vec<String>) {
    let limits = Limits::default();
    let bundle = match job.read {
        Read::Csv(text) => jira::from_csv(&text, &job.project, limits),
        Read::Api(base, credentials) => {
            match crate::outgoing::send::pinned_client(&base, st.cfg.import_allow_private, TIMEOUT)
                .await
            {
                Ok((http, _)) => jira::fetch(http, &base, credentials, &job.project, limits).await,
                Err(why) => Err(anyhow::anyhow!("{why}")),
            }
        }
    };
    match bundle {
        Ok(mut bundle) => {
            // An admin chose the source: nothing it says may write in an existing member's
            // name, so people never match members by the email it gives.
            for person in &mut bundle.people {
                person.email = None;
            }
            let issues = bundle.issues.len() as i32;
            let applying = crate::import::apply(st, job.workspace, job.importer, &bundle, true);
            match tokio::time::timeout(limits.time, applying).await {
                Ok(Ok(report)) => ("done", issues, report),
                Ok(Err(e)) => ("failed", issues, vec![format!("Not imported: {e}")]),
                Err(_) => ("failed", issues, vec!["The import took too long.".into()]),
            }
        }
        Err(e) => ("failed", 0, vec![format!("Not read: {e}")]),
    }
}
