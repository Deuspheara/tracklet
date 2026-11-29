//! Writing, once: GitHub takes no idempotency key, so what is written carries a hidden marker,
//! and a write that may have happened is looked for before it is made again.
//!
//! Owns: `write_once`, `marker`.
//! Not allowed: writing anything without a marker.
use super::pulls::repo_path;
use super::{GitHubApp, MAX_PAGES};
use crate::*;
use reqwest::Method;
use serde_json::{Value, json};

/// Longest comment GitHub takes.
const MAX_COMMENT: usize = 60_000;

/// The hidden line that says which write made a comment.
pub(crate) fn marker(key: &EffectKey) -> Result<String> {
    let plain = !key.0.is_empty()
        && key.0.len() <= 120
        && key
            .0
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b":_-./".contains(&b));
    if !plain {
        return Err(ConnectorError::Invalid("not an effect key".into()));
    }
    Ok(format!("<!-- tracklet:{} -->", key.0))
}

fn receipt(comment: &Value) -> Result<Receipt> {
    Ok(Receipt {
        id: comment["id"]
            .as_u64()
            .ok_or_else(|| ConnectorError::Invalid("GitHub sent no comment id".into()))?
            .to_string(),
        url: comment["html_url"].as_str().unwrap_or_default().to_string(),
    })
}

impl GitHubApp {
    pub(crate) async fn write_once(
        &self,
        c: &ConnectionRef,
        op: &ProviderOp,
        key: &EffectKey,
    ) -> Result<Receipt> {
        let ProviderOp::Comment { repo, number, body } = op;
        let mark = marker(key)?;
        repo_path(&Stream(repo.clone()))?;
        if *number <= 0 || body.len() > MAX_COMMENT {
            return Err(ConnectorError::Invalid(
                "not something that can be written".into(),
            ));
        }
        let path = format!("/repos/{repo}/issues/{number}/comments");
        // Made before? The newest comments are where it would be.
        for page in 1..=MAX_PAGES {
            let answer = self
                .as_installation(c, || {
                    self.request(Method::GET, &path)
                        .query(&[("per_page", "100"), ("page", &page.to_string())])
                })
                .await?;
            let listed = answer.json()?.as_array().cloned().unwrap_or_default();
            let made = listed
                .iter()
                .find(|c| c["body"].as_str().is_some_and(|b| b.contains(&mark)));
            if let Some(comment) = made {
                return receipt(comment);
            }
            if listed.len() < 100 {
                break;
            }
        }
        let text = format!("{body}\n\n{mark}");
        let answer = self
            .as_installation(c, || {
                self.request(Method::POST, &path)
                    .json(&json!({ "body": text }))
            })
            .await?;
        receipt(&answer.json()?)
    }
}
