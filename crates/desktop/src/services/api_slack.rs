//! A person's own Slack settings (`crates/server/src/integrations/slack/link.rs`, ADR 0032):
//! whether their Slack account is linked, linking it in the browser, unlinking, and whether their
//! notifications are sent there.
//!
//! Owns: `SlackMine` and the matching `ApiClient` methods.
//! Not allowed: rendering. Linking happens in the browser, which Slack sends back to.
use crate::api_client::ApiClient;
use crate::i18n;
use reqwest::Method;
use serde_json::{Value, json};
use std::future::Future;

/// What the server says of the person's Slack link in this workspace.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SlackMine {
    /// Slack is connected to the workspace, so the person can link their account.
    pub available: bool,
    pub linked: bool,
    /// Their name in Slack, when linked.
    pub account: Option<String>,
    /// Which notifications are sent: bit `n` for the kind the inbox numbers `n`.
    pub kinds: i64,
}

impl SlackMine {
    /// Anything is sent at all.
    pub fn on(&self) -> bool {
        self.kinds != 0
    }
}

pub(crate) fn parse(v: &Value) -> Option<SlackMine> {
    Some(SlackMine {
        available: v["available"].as_bool()?,
        linked: v["linked"].as_bool()?,
        account: v["account"].as_str().map(Into::into),
        kinds: v["kinds"].as_i64()?,
    })
}

impl ApiClient {
    fn slack_path(&self, tail: &str) -> String {
        format!("/workspaces/{}/chat/slack{tail}", self.workspace)
    }

    /// `GET /workspaces/{id}/chat/slack`.
    pub fn slack_mine(&self) -> impl Future<Output = Result<SlackMine, String>> + use<> {
        let me = self.clone();
        let path = self.slack_path("");
        async move {
            let j = me.call(Method::GET, path, None).await?;
            parse(&j).ok_or_else(|| i18n::t(i18n::MAC_SERVICES_UNEXPECTED_ANSWER).into())
        }
    }

    /// `PUT /workspaces/{id}/chat/slack`: all kinds (`-1`) or none (`0`).
    pub fn slack_send(&self, on: bool) -> impl Future<Output = Result<SlackMine, String>> + use<> {
        let me = self.clone();
        let path = self.slack_path("");
        async move {
            let body = json!({ "kinds": if on { -1 } else { 0 } });
            let j = me.call(Method::PUT, path, Some(body)).await?;
            parse(&j).ok_or_else(|| i18n::t(i18n::MAC_SERVICES_UNEXPECTED_ANSWER).into())
        }
    }

    /// `POST .../link`: where to sign in to Slack.
    pub fn slack_link(&self) -> impl Future<Output = Result<String, String>> + use<> {
        let me = self.clone();
        let path = self.slack_path("/link");
        async move {
            let j = me.call(Method::POST, path, None).await?;
            j["url"]
                .as_str()
                .filter(|u| u.starts_with("https://") || u.starts_with("http://"))
                .map(Into::into)
                .ok_or_else(|| i18n::t(i18n::MAC_SERVICES_UNEXPECTED_ANSWER).into())
        }
    }

    /// `DELETE .../link`.
    pub fn slack_unlink(&self) -> impl Future<Output = Result<(), String>> + use<> {
        let me = self.clone();
        let path = self.slack_path("/link");
        async move { me.call(Method::DELETE, path, None).await.map(|_| ()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_link() {
        let mine = parse(&json!({
            "available": true, "linked": true, "account": "Ada", "kinds": 9_223_372_036_854_775_807i64,
        }))
        .unwrap();
        assert!(mine.linked && mine.on());
        assert_eq!(mine.account.as_deref(), Some("Ada"));
        assert!(parse(&json!({"available": true})).is_none());
    }
}
