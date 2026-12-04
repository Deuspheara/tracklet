//! Reading: the projects a connection maintains, and each one's merge requests oldest change
//! first after a cursor.
//!
//! Owns: `projects`, `check_merge_requests`, `changed_merge_requests`, `merge_request`,
//! `project_id`. A stream is a project's path (`group/sub/project`).
//! Not allowed: judging what a merge request means.
use super::http::encode;
use super::{GitLab, MAX_PAGES};
use crate::*;
use reqwest::Method;
use serde_json::Value;

/// Merge requests read in one request.
const PER_PAGE: usize = 50;
/// Pages of merge requests read in one go.
const CHANGE_PAGES: usize = 10;
/// Before the first read, only what changed this recently is read.
const FIRST_READ_DAYS: i64 = 30;

/// A project path as GitLab allows it: it goes into a path, encoded.
pub(crate) fn project_path(stream: &Stream) -> Result<&str> {
    let part = |p: &str| {
        !p.is_empty()
            && p != "."
            && p != ".."
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b))
    };
    let parts: Vec<&str> = stream.0.split('/').collect();
    if parts.len() >= 2
        && parts.len() <= 21
        && parts.iter().all(|p| part(p))
        && stream.0.len() <= 255
    {
        Ok(&stream.0)
    } else {
        Err(ConnectorError::Invalid("not a project".into()))
    }
}

fn list(answer: Value) -> Result<Vec<Value>> {
    match answer {
        Value::Array(items) => Ok(items),
        _ => Err(ConnectorError::Invalid("GitLab did not send a list".into())),
    }
}

/// When to read from: the cursor, or a month back before the first read.
fn since(at: &Cursor) -> String {
    at.since.clone().unwrap_or_else(|| {
        let ms = super::http::now_ms() - FIRST_READ_DAYS * 86_400_000;
        crate::gitlab::hooks::rfc3339(ms / 1000)
    })
}

impl GitLab {
    pub(crate) async fn projects(&self, c: &ConnectionRef) -> Result<Vec<Stream>> {
        let local = self.local_of(c)?.to_string();
        // OAuth adds hooks, which needs Maintainer; a read-only token only reads, so Reporter
        // is enough to see merge requests.
        let level = if self.personal(c).await? { "20" } else { "40" };
        let mut found = vec![];
        let mut ids = vec![];
        for page in 1..=MAX_PAGES {
            let answer = self
                .as_connection(c, || {
                    self.api(Method::GET, "/projects").query(&[
                        ("membership", "true"),
                        ("min_access_level", level),
                        ("simple", "true"),
                        ("archived", "false"),
                        ("per_page", "100"),
                        ("page", &page.to_string()),
                    ])
                })
                .await?;
            let more = answer.next_page;
            for p in list(answer.json()?)? {
                let (Some(path), Some(id)) = (p["path_with_namespace"].as_str(), p["id"].as_u64())
                else {
                    continue;
                };
                let stream = Stream(path.to_string());
                if project_path(&stream).is_ok() {
                    ids.push((path.to_ascii_lowercase(), id));
                    found.push(stream);
                }
            }
            if !more {
                break;
            }
        }
        let mut known = self.ids.lock();
        known.retain(|(l, _), _| *l != local);
        for (path, id) in ids {
            known.insert((local.clone(), path), id);
        }
        Ok(found)
    }

    /// The numeric id of a project, as listed, or asked for.
    pub(crate) async fn project_id(&self, c: &ConnectionRef, stream: &Stream) -> Result<u64> {
        let local = self.local_of(c)?.to_string();
        let path = project_path(stream)?;
        let key = (local, path.to_ascii_lowercase());
        if let Some(id) = self.ids.lock().get(&key) {
            return Ok(*id);
        }
        let answer = self
            .as_connection(c, || {
                self.api(Method::GET, &format!("/projects/{}", encode(path)))
            })
            .await?;
        let id = answer.json()?["id"]
            .as_u64()
            .ok_or_else(|| ConnectorError::Invalid("GitLab named no project".into()))?;
        self.ids.lock().insert(key, id);
        Ok(id)
    }

    async fn list_merge_requests(
        &self,
        c: &ConnectionRef,
        stream: &Stream,
        after: &str,
        per_page: usize,
        page: usize,
    ) -> Result<(Vec<Value>, bool)> {
        let path = encode(project_path(stream)?);
        let answer = self
            .as_connection(c, || {
                self.api(Method::GET, &format!("/projects/{path}/merge_requests"))
                    .query(&[
                        ("updated_after", after),
                        ("order_by", "updated_at"),
                        ("sort", "asc"),
                        ("state", "all"),
                        ("scope", "all"),
                        ("per_page", &per_page.to_string()),
                        ("page", &page.to_string()),
                    ])
            })
            .await?;
        let more = answer.next_page;
        Ok((list(answer.json()?)?, more))
    }

    /// One merge request changed after the cursor is enough to say so.
    pub(crate) async fn check_merge_requests(
        &self,
        c: &ConnectionRef,
        stream: &Stream,
        at: &Cursor,
    ) -> Result<Check> {
        let (items, _) = self
            .list_merge_requests(c, stream, &since(at), 1, 1)
            .await?;
        // Updated on or after the cursor: the newest read last time comes back, so it is left out.
        let changed = items
            .iter()
            .any(|i| i["updated_at"].as_str() > at.since.as_deref());
        Ok(Check {
            changed: changed || at.since.is_none(),
            tag: None,
        })
    }

    pub(crate) async fn changed_merge_requests(
        &self,
        c: &ConnectionRef,
        stream: &Stream,
        at: &Cursor,
    ) -> Result<Page> {
        let from = since(at);
        let mut items = vec![];
        let mut truncated = false;
        for page in 1..=CHANGE_PAGES {
            let (listed, more) = self
                .list_merge_requests(c, stream, &from, PER_PAGE, page)
                .await?;
            items.extend(listed);
            if !more {
                break;
            }
            truncated = page == CHANGE_PAGES;
        }
        let newest = items
            .iter()
            .filter_map(|i| i["updated_at"].as_str())
            .max()
            .map(str::to_string);
        Ok(Page {
            items,
            next: Cursor {
                since: newest.or_else(|| at.since.clone()),
                tag: None,
            },
            truncated,
        })
    }

    pub(crate) async fn merge_request(
        &self,
        c: &ConnectionRef,
        stream: &Stream,
        number: i64,
    ) -> Result<Value> {
        if number <= 0 {
            return Err(ConnectorError::Invalid("not a merge request".into()));
        }
        let path = encode(project_path(stream)?);
        let answer = self
            .as_connection(c, || {
                self.api(
                    Method::GET,
                    &format!("/projects/{path}/merge_requests/{number}"),
                )
            })
            .await?;
        answer.json()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_project_paths_go_into_addresses() {
        for ok in ["a/b", "group/sub/my.project", "a-b/c_d"] {
            assert!(project_path(&Stream(ok.into())).is_ok(), "{ok}");
        }
        for no in ["a", "a/../b", "a/b c", "a//b", "a/b?x", "/a/b"] {
            assert!(project_path(&Stream(no.into())).is_err(), "{no}");
        }
    }
}
