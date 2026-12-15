//! Reading: the installation's repositories, and each one's pull requests newest change first.
//!
//! Owns: `repositories`, `check_pulls`, `changed_pulls`, `pull`. A stream is a repository's
//! `owner/name`. The cheap question is one conditional request: an unchanged list answers `304`,
//! which GitHub does not count against the rate limit.
//! Not allowed: judging what a pull request means.
use super::{GitHubApp, MAX_PAGES};
use crate::*;
use reqwest::{Method, StatusCode, header};
use serde_json::Value;

/// Pull requests read in one request.
const PER_PAGE: usize = 50;
/// A cursor before any pull request.
const BEGINNING: &str = "1970-01-01T00:00:00Z";

/// `owner/name` as GitHub allows it: it goes into a path.
pub(super) fn repo_path(stream: &Stream) -> Result<&str> {
    let part = |p: &str| {
        !p.is_empty()
            && p != "."
            && p != ".."
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b))
    };
    match stream.0.split_once('/') {
        Some((owner, name)) if part(owner) && part(name) => Ok(&stream.0),
        _ => Err(ConnectorError::Invalid("not a repository".into())),
    }
}

/// When the item last changed, as GitHub writes it (`2026-01-31T12:34:56Z`): these sort as text.
fn updated(item: &Value) -> &str {
    item["updated_at"].as_str().unwrap_or(BEGINNING)
}

fn list(answer: Value) -> Result<Vec<Value>> {
    match answer {
        Value::Array(items) => Ok(items),
        _ => Err(ConnectorError::Invalid("GitHub did not send a list".into())),
    }
}

impl GitHubApp {
    pub(crate) async fn repositories(&self, c: &ConnectionRef) -> Result<Vec<Stream>> {
        let mut found = vec![];
        for page in 1..=MAX_PAGES {
            let answer = self
                .as_installation(c, || {
                    self.request(Method::GET, "/installation/repositories")
                        .query(&[("per_page", "100"), ("page", &page.to_string())])
                })
                .await?;
            let listed = answer.json()?["repositories"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            let full = listed.len();
            found.extend(
                listed
                    .iter()
                    .filter_map(|r| r["full_name"].as_str())
                    .map(|name| Stream(name.to_string())),
            );
            if full < 100 {
                break;
            }
        }
        Ok(found)
    }

    /// A page of pull requests of `state`, newest change first, conditional on `tag`.
    async fn list_pulls(
        &self,
        c: &ConnectionRef,
        stream: &Stream,
        state: &str,
        per_page: usize,
        page: usize,
        tag: Option<&str>,
    ) -> Result<super::http::Answer> {
        let path = format!("/repos/{}/pulls", repo_path(stream)?);
        let answer = self.as_installation(c, || {
            let request = self.request(Method::GET, &path).query(&[
                ("state", state),
                ("sort", "updated"),
                ("direction", "desc"),
                ("per_page", &per_page.to_string()),
                ("page", &page.to_string()),
            ]);
            match tag {
                Some(tag) => request.header(header::IF_NONE_MATCH, tag),
                None => request,
            }
        });
        // One repository closed to us (access blocked, say) is skipped: the installation
        // itself is refused when its token is made or its repositories are listed.
        match answer.await {
            Err(ConnectorError::Refused(_)) => Err(ConnectorError::NotFound),
            other => other,
        }
    }

    pub(crate) async fn check_pulls(
        &self,
        c: &ConnectionRef,
        stream: &Stream,
        at: &Cursor,
    ) -> Result<Check> {
        let answer = self
            .list_pulls(c, stream, "all", 1, 1, at.tag.as_deref())
            .await?;
        if answer.status == StatusCode::NOT_MODIFIED {
            return Ok(Check {
                changed: false,
                tag: at.tag.clone(),
            });
        }
        let newest = list(answer.json()?)?;
        // At the cursor's own second counts: another may have changed in that second since.
        let changed = match (&at.since, newest.first()) {
            (None, _) => true,
            (Some(since), Some(item)) => updated(item) >= since.as_str(),
            (Some(_), None) => false,
        };
        Ok(Check {
            changed,
            tag: answer.tag,
        })
    }

    /// Before the first read: the open pull requests. After it: all that changed since, oldest
    /// first, with the cursor moved past what is given.
    pub(crate) async fn changed_pulls(
        &self,
        c: &ConnectionRef,
        stream: &Stream,
        at: &Cursor,
    ) -> Result<Page> {
        // The newest change of all, where the next read starts if this one finds nothing.
        let first = self.list_pulls(c, stream, "all", 1, 1, None).await?;
        let tag = first.tag.clone();
        let newest = list(first.json()?)?
            .first()
            .map(|item| updated(item).to_string());
        let state = if at.since.is_some() { "all" } else { "open" };
        let mut items = vec![];
        let mut truncated = false;
        for page in 1..=MAX_PAGES {
            let answer = self
                .list_pulls(c, stream, state, PER_PAGE, page, None)
                .await?;
            let listed = list(answer.json()?)?;
            let full = listed.len() == PER_PAGE;
            let mut reached = false;
            for item in listed {
                match &at.since {
                    Some(since) if updated(&item) < since.as_str() => reached = true,
                    _ => items.push(item),
                }
            }
            if reached || !full {
                break;
            }
            truncated = page == MAX_PAGES;
        }
        if truncated {
            // The cursor moves on regardless: the changes older than these are not read.
            tracing::warn!(repository = %stream.0, "more pull requests changed than one run reads");
        }
        items.sort_by(|a, b| updated(a).cmp(updated(b)));
        let since = newest
            .or_else(|| at.since.clone())
            .unwrap_or_else(|| BEGINNING.to_string());
        Ok(Page {
            items,
            next: Cursor {
                since: Some(since),
                tag,
            },
            truncated,
        })
    }

    pub(crate) async fn pull(
        &self,
        c: &ConnectionRef,
        stream: &Stream,
        number: i64,
    ) -> Result<Value> {
        let path = format!("/repos/{}/pulls/{number}", repo_path(stream)?);
        self.as_installation(c, || self.request(Method::GET, &path))
            .await?
            .json()
    }
}
