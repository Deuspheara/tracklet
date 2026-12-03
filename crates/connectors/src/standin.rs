//! A connector with no outside service, for tests, captures and trials: connecting succeeds at
//! once with a made-up account, it lists three resources that never change, and it has no webhook
//! and writes nothing. It proves that the screens and routes work from a description alone.
//!
//! Owns: `StandIn`, `RESOURCES`.
//! Not allowed: use on a server people rely on (the server registers it only when asked).
use crate::*;
use async_trait::async_trait;
use std::sync::Arc;

/// What every stand-in connection reads.
pub const RESOURCES: [&str; 3] = ["alpha", "beta", "gamma"];
/// The code the stand-in hands back, and accepts.
const CODE: &str = "stand-in";
const ACCOUNT_PREFIX: &str = "standin-";

pub struct StandIn {
    /// Where the browser is sent back to: the server's callback for this connector.
    callback: String,
}

impl StandIn {
    pub fn new(callback: impl Into<String>) -> Self {
        Self {
            callback: callback.into(),
        }
    }

    pub fn description() -> Description {
        Description {
            id: Provider::StandIn,
            name: "Stand-in",
            summary: "A connector with no outside service, to try connections with.",
            sign_in: SignIn::None,
            abilities: vec![],
            events: vec![],
            resources: Some(Resources {
                one: "resource",
                many: "resources",
                url: None,
                per_team: true,
                default_all: true,
            }),
            settings: vec!["CONNECTOR_STAND_IN"],
            link_hosts: vec![],
            page: None,
            webhook_path: None,
            personal_grant: false,
        }
    }

    /// Registered with what it has: connecting and listing.
    pub fn registered(self) -> Registered {
        let me = Arc::new(self);
        let mut r = Registered::bare(Self::description());
        r.connect = Some(me.clone());
        r.sync = Some(me);
        r
    }
}

#[async_trait]
impl Connect for StandIn {
    fn begin_connect(&self, state: &str, _verifier: &str) -> Result<String> {
        // One account per flow, named after the flow so that two workspaces never share one.
        let account: String = state
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .take(16)
            .collect();
        let id = format!("{ACCOUNT_PREFIX}{account}");
        let url = url::Url::parse_with_params(
            &self.callback,
            [("state", state), ("code", CODE), ("id", id.as_str())],
        )
        .map_err(|e| ConnectorError::Invalid(format!("the callback address: {e}")))?;
        Ok(url.into())
    }

    async fn finish_connect(&self, back: &ConnectReturn) -> Result<Connected> {
        let named = back
            .claimed_id
            .strip_prefix(ACCOUNT_PREFIX)
            .is_some_and(|rest| {
                !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric())
            });
        if back.code != CODE || !named {
            return Err(ConnectorError::Refused("not a stand-in sign-in".into()));
        }
        Ok(Connected {
            connection: ConnectionRef::new(Provider::StandIn, back.claimed_id.clone()),
            account: "Stand-in account".into(),
            tokens: None,
        })
    }

    async fn disconnect(&self, _: &ConnectionRef) -> Result<()> {
        Ok(())
    }
}

#[async_trait]
impl SyncSource for StandIn {
    async fn streams(&self, _: &ConnectionRef) -> Result<Vec<Stream>> {
        Ok(RESOURCES.iter().map(|r| Stream((*r).into())).collect())
    }

    /// Nothing ever changes; the tag marks the stream as read once.
    async fn check(&self, _: &ConnectionRef, _: &Stream, _: &Cursor) -> Result<Check> {
        Ok(Check {
            changed: false,
            tag: Some("unchanged".into()),
        })
    }

    async fn changes(&self, _: &ConnectionRef, _: &Stream, at: &Cursor) -> Result<Page> {
        Ok(Page {
            items: vec![],
            next: at.clone(),
            truncated: false,
        })
    }

    async fn item(&self, _: &ConnectionRef, _: &Stream, _: i64) -> Result<serde_json::Value> {
        Err(ConnectorError::NotFound)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn connects_only_what_it_sent_out() {
        let s = StandIn::new("https://t.example/api/web/integrations/standin/callback");
        let url = url::Url::parse(&s.begin_connect("abc123", "v").unwrap()).unwrap();
        let query: BTreeMap<String, String> = url.query_pairs().into_owned().collect();
        assert_eq!(query["state"], "abc123");
        let Returned::Back(back) = s.read_return(&query) else {
            panic!("waiting")
        };
        let done = s.finish_connect(&back).await.unwrap();
        assert_eq!(done.connection.provider, Provider::StandIn);
        assert_eq!(done.connection.external_id, "standin-abc123");
        for (code, id) in [("x", "standin-abc"), (CODE, "github-1"), (CODE, "standin-")] {
            let back = ConnectReturn {
                code: code.into(),
                claimed_id: id.into(),
                ..Default::default()
            };
            assert!(s.finish_connect(&back).await.is_err(), "{code} {id}");
        }
        let r = s.registered();
        assert_eq!(
            r.description().abilities,
            vec![Ability::Connect, Ability::Sync]
        );
        assert!(r.webhook.is_none());
    }
}
