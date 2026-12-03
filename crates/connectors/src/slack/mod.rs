//! Slack over OAuth (ADR 0032): one app per server is installed in a Slack workspace, its bot
//! token is kept in the server's vault (reached through `TokenStore`) and refreshed there when
//! Slack rotates it; channels are listed for teams to choose; requests from Slack are checked by
//! their signature (`sign`); people are linked by Sign in with Slack (`identity`).
//!
//! Owns: `Slack`, `Settings`, `description`, `registered`, `Channel`. Parts: `http` (one call,
//! tokens through the vault, Slack's `ok: false` read), `sign` (request signatures), `identity`
//! (OpenID Connect).
//! Not allowed: product rules (what is posted, who may act), storing a token, logging a token or
//! an answer's body, or calling any address but `Settings::api_url` and `Settings::web_url`.
mod http;
pub mod identity;
pub mod sign;

pub use http::error_code;

use crate::*;
use async_trait::async_trait;
use parking_lot::Mutex;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::Duration;

/// What the bot may do: nothing more (ADR 0032, section 1).
pub const BOT_SCOPES: &str =
    "commands,chat:write,chat:write.public,links:read,links:write,channels:read";
/// Most pages of channels read (200 a page).
const CHANNEL_PAGES: usize = 10;

/// The server's Slack app and addresses, from its environment.
#[derive(Clone)]
pub struct Settings {
    /// `https://slack.com/api`, or a stand-in's.
    pub api_url: String,
    /// `https://slack.com`, where people are sent to agree, or a stand-in's.
    pub web_url: String,
    pub client_id: String,
    pub client_secret: Secret,
    /// The app's id (`A…`): requests must name it.
    pub app_id: String,
    /// Where Slack sends the browser back after an install.
    pub callback: String,
    /// Where Slack sends the browser back after Sign in with Slack.
    pub identity_callback: String,
}

impl std::fmt::Debug for Settings {
    /// Without the secret.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Settings")
            .field("api_url", &self.api_url)
            .field("client_id", &self.client_id)
            .field("app_id", &self.app_id)
            .finish_non_exhaustive()
    }
}

/// A public channel the app can post to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Channel {
    pub id: String,
    pub name: String,
}

pub struct Slack {
    pub(crate) settings: Settings,
    pub(crate) client: reqwest::Client,
    pub(crate) vault: Arc<dyn TokenStore>,
    /// Channel names by connection and id, as last listed.
    names: Mutex<HashMap<String, BTreeMap<String, String>>>,
}

/// Whether `id` looks like one of Slack's ids (`T…`, `U…`, `C…`): capitals and digits.
pub fn is_slack_id(id: &str) -> bool {
    (2..=40).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

impl Slack {
    pub fn new(mut settings: Settings, vault: Arc<dyn TokenStore>) -> anyhow::Result<Self> {
        settings.api_url = settings.api_url.trim_end_matches('/').to_string();
        settings.web_url = settings.web_url.trim_end_matches('/').to_string();
        for u in [&settings.api_url, &settings.web_url] {
            let parsed = url::Url::parse(u)?;
            anyhow::ensure!(
                matches!(parsed.scheme(), "https" | "http") && parsed.host_str().is_some(),
                "a Slack address must be http(s) with a host"
            );
        }
        anyhow::ensure!(
            is_slack_id(&settings.app_id),
            "SLACK_APP_ID is not an app id"
        );
        // No redirect: a token is never sent anywhere but Slack.
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("Tracklet")
            .build()?;
        Ok(Self {
            settings,
            client,
            vault,
            names: Default::default(),
        })
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The public channels of `c` the app may post to: not archived and not shared with another
    /// organisation.
    pub async fn channels(&self, c: &ConnectionRef) -> Result<Vec<Channel>> {
        let mut found = vec![];
        let mut cursor = String::new();
        for _ in 0..CHANNEL_PAGES {
            let mut body = json!({
                "types": "public_channel",
                "exclude_archived": true,
                "limit": 200,
            });
            if !cursor.is_empty() {
                body["cursor"] = json!(cursor);
            }
            let answer = self.call(c, "conversations.list", body).await?;
            for ch in answer["channels"].as_array().into_iter().flatten() {
                if let Some(channel) = postable(ch) {
                    found.push(channel);
                }
            }
            cursor = answer["response_metadata"]["next_cursor"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            if cursor.is_empty() {
                break;
            }
        }
        if let Some(local) = &c.local_id {
            let names = found
                .iter()
                .map(|ch| (ch.id.clone(), ch.name.clone()))
                .collect();
            self.names.lock().insert(local.clone(), names);
        }
        Ok(found)
    }

    /// Whether channel `id` of `c` may be posted to or previewed into: public, not archived, not
    /// shared with another organisation. A channel Slack does not show is not.
    pub async fn open_channel(&self, c: &ConnectionRef, id: &str) -> Result<bool> {
        if !id.starts_with('C') || !is_slack_id(id) {
            return Ok(false);
        }
        match self
            .call(c, "conversations.info", json!({ "channel": id }))
            .await
        {
            Ok(answer) => Ok(postable(&answer["channel"]).is_some()),
            Err(ConnectorError::NotFound) => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// Post `message` (blocks and a fallback text) to `channel` (a channel or a user id), with
    /// Slack's own previews and name links off.
    pub async fn post(&self, c: &ConnectionRef, channel: &str, mut message: Value) -> Result<()> {
        message["channel"] = json!(channel);
        message["unfurl_links"] = json!(false);
        message["unfurl_media"] = json!(false);
        message["link_names"] = json!(false);
        self.call(c, "chat.postMessage", message).await.map(|_| ())
    }

    /// Previews of links in a message, keyed by the link.
    pub async fn unfurl(
        &self,
        c: &ConnectionRef,
        channel: &str,
        ts: &str,
        unfurls: Value,
    ) -> Result<()> {
        let body = json!({ "channel": channel, "ts": ts, "unfurls": unfurls });
        self.call(c, "chat.unfurl", body).await.map(|_| ())
    }

    /// Open a form for the person who just acted (`trigger_id` lives three seconds).
    pub async fn open_view(&self, c: &ConnectionRef, trigger_id: &str, view: Value) -> Result<()> {
        let body = json!({ "trigger_id": trigger_id, "view": view });
        self.call(c, "views.open", body).await.map(|_| ())
    }

    /// The address of a message, to quote it.
    pub async fn permalink(&self, c: &ConnectionRef, channel: &str, ts: &str) -> Result<String> {
        let body = json!({ "channel": channel, "message_ts": ts });
        let answer = self.call(c, "chat.getPermalink", body).await?;
        answer["permalink"]
            .as_str()
            .filter(|p| p.starts_with("https://") && p.len() <= 500)
            .map(str::to_string)
            .ok_or_else(|| ConnectorError::Invalid("Slack sent no permalink".into()))
    }
}

/// A channel from Slack's answer, when the app may post there.
fn postable(ch: &Value) -> Option<Channel> {
    let flag = |k: &str| ch[k].as_bool().unwrap_or(false);
    let public = ch["is_channel"].as_bool().unwrap_or(false) && !flag("is_private");
    let shared = flag("is_ext_shared") || flag("is_shared") || flag("is_org_shared");
    let pending = ch["pending_shared"]
        .as_array()
        .is_some_and(|p| !p.is_empty())
        || flag("is_pending_ext_shared");
    if !public || shared || pending || flag("is_archived") {
        return None;
    }
    let id = ch["id"].as_str().filter(|id| is_slack_id(id))?;
    let name: String = ch["name"]
        .as_str()?
        .chars()
        .filter(|c| !c.is_control())
        .take(80)
        .collect();
    Some(Channel {
        id: id.to_string(),
        name,
    })
}

#[async_trait]
impl Connect for Slack {
    /// Slack's install page; Slack does not take PKCE from an app with a secret, so `verifier`
    /// is not sent. No user scope: no person's token is asked for here.
    fn begin_connect(&self, state: &str, _verifier: &str) -> Result<String> {
        let s = &self.settings;
        let url = url::Url::parse_with_params(
            &format!("{}/oauth/v2/authorize", s.web_url),
            [
                ("client_id", s.client_id.as_str()),
                ("scope", BOT_SCOPES),
                ("redirect_uri", s.callback.as_str()),
                ("state", state),
            ],
        )
        .map_err(|e| ConnectorError::Invalid(format!("Slack's address: {e}")))?;
        Ok(url.into())
    }

    fn read_return(&self, query: &BTreeMap<String, String>) -> Returned {
        if query.contains_key("error") {
            return Returned::Waiting(
                "Slack did not install the app: connect again to retry".into(),
            );
        }
        Returned::Back(ConnectReturn {
            code: query.get("code").cloned().unwrap_or_default(),
            ..Default::default()
        })
    }

    async fn finish_connect(&self, back: &ConnectReturn) -> Result<Connected> {
        self.install(back).await
    }

    /// Nothing: a bot token is the Slack workspace's installation, which another connection may
    /// still use (ADR 0032). Only `disconnect` uninstalls.
    async fn release_tokens(&self, _tokens: &Tokens) -> Result<()> {
        Ok(())
    }

    /// The app uninstalled from the Slack workspace, best effort.
    async fn disconnect(&self, c: &ConnectionRef) -> Result<()> {
        if let Err(e) = self.uninstall(c).await {
            tracing::warn!(error = %e, "Slack could not uninstall the app");
        }
        Ok(())
    }
}

#[async_trait]
impl SyncSource for Slack {
    /// The channels, by id.
    async fn streams(&self, c: &ConnectionRef) -> Result<Vec<Stream>> {
        Ok(self
            .channels(c)
            .await?
            .into_iter()
            .map(|ch| Stream(ch.id))
            .collect())
    }

    /// Nothing is read from a channel: a stream is only there to be chosen.
    async fn check(&self, _c: &ConnectionRef, _stream: &Stream, _at: &Cursor) -> Result<Check> {
        Ok(Check {
            changed: false,
            tag: Some("listed".into()),
        })
    }

    async fn changes(&self, _c: &ConnectionRef, _stream: &Stream, at: &Cursor) -> Result<Page> {
        Ok(Page {
            items: vec![],
            next: at.clone(),
            truncated: false,
        })
    }

    async fn item(&self, _c: &ConnectionRef, _stream: &Stream, _number: i64) -> Result<Value> {
        Err(ConnectorError::NotFound)
    }

    async fn labels(&self, c: &ConnectionRef) -> BTreeMap<String, String> {
        c.local_id
            .as_ref()
            .and_then(|l| self.names.lock().get(l).cloned())
            .unwrap_or_default()
    }
}

/// The connector, registered with what it has: connecting and listing channels. Slack's own
/// requests come to the server's Slack routes, not to the generic webhook.
pub fn registered(slack: Slack) -> Registered {
    let me = Arc::new(slack);
    let mut r = Registered::bare(description());
    r.connect = Some(me.clone());
    r.sync = Some(me);
    r
}

/// What Slack is, for the screens and the server.
pub fn description() -> Description {
    Description {
        id: Provider::Slack,
        name: "Slack",
        summary: "Create issues from messages and with /tracklet, see previews of Tracklet links, \
                  and send each team's news to the channels it chooses. People link their own \
                  Slack account to be told of their notifications there.",
        sign_in: SignIn::Oauth,
        abilities: vec![],
        events: vec!["link_shared", "app_uninstalled", "tokens_revoked"],
        resources: Some(Resources {
            one: "channel",
            many: "channels",
            url: None,
            per_team: true,
            default_all: false,
        }),
        settings: vec![
            "SLACK_CLIENT_ID",
            "SLACK_CLIENT_SECRET",
            "SLACK_SIGNING_SECRET",
            "SLACK_APP_ID",
            "TOKEN_VAULT_KEYS_FILE",
        ],
        link_hosts: vec![],
        page: None,
        webhook_path: Some("/webhooks/slack/events"),
        personal_grant: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_public_unshared_channels_are_postable() {
        let ch = |extra: Value| {
            let mut c = json!({"id": "C123", "name": "eng", "is_channel": true});
            for (k, v) in extra.as_object().unwrap() {
                c[k] = v.clone();
            }
            postable(&c)
        };
        assert_eq!(
            ch(json!({})),
            Some(Channel {
                id: "C123".into(),
                name: "eng".into()
            })
        );
        assert!(ch(json!({"is_ext_shared": true})).is_none());
        assert!(ch(json!({"is_shared": true})).is_none());
        assert!(ch(json!({"is_org_shared": true})).is_none());
        assert!(ch(json!({"is_private": true})).is_none());
        assert!(ch(json!({"is_archived": true})).is_none());
        assert!(ch(json!({"pending_shared": ["T9"]})).is_none());
        assert!(ch(json!({"id": "c-lower"})).is_none());
    }
}
