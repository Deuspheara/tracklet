//! Microsoft Teams through the Bot Connector (TRK-181, ADR 0035): one bot per server, whose
//! credentials are the server's own (no token per connection, nothing in the vault). A Microsoft
//! 365 organisation (a tenant) is connected by a Tracklet admin signing in with Microsoft; the bot
//! learns a channel when it is added to the channel's team or the channel is made, and posts each
//! team's news there. Requests from Teams are checked by their token (`jwt`).
//!
//! Owns: `Teams`, `Settings`, `Channel`, `description`, `registered`, `is_tenant_id`,
//! `is_conversation_id`. Parts:
//! `jwt` (the Bot Connector's tokens on requests), `http` (calls to the Bot Connector and the bot's
//! own token), `identity` (Sign in with Microsoft, to connect a tenant).
//! Not allowed: product rules (what is posted, who may act), keeping or logging a token, calling
//! any address but `Settings`' and a checked `serviceUrl`.
mod http;
pub mod identity;
pub mod jwt;

pub use http::channel_of;

use crate::*;
use async_trait::async_trait;
use parking_lot::Mutex;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

/// The tenant every personal Microsoft account shares: never an organisation to connect.
pub const CONSUMER_TENANT: &str = "9188040d-6c67-4c5b-b112-36a304b66dad";
/// The Bot Connector's tokens are issued by this, and only this.
pub const ISSUER: &str = "https://api.botframework.com";
/// The channel id Teams' requests carry, which the signing key must be endorsed for.
pub const CHANNEL_ID: &str = "msteams";

/// The server's Teams bot and the addresses it uses, from its environment.
#[derive(Clone)]
pub struct Settings {
    /// `https://login.microsoftonline.com`, or a stand-in's: sign-in and the bot's own token.
    pub login_url: String,
    /// The Bot Connector's OpenID metadata, which names its signing keys:
    /// `https://login.botframework.com/v1/.well-known/openidconfiguration`, or a stand-in's.
    pub openid_url: String,
    /// The bot's Microsoft app id (a GUID): what requests' tokens must be for.
    pub app_id: String,
    pub app_secret: Secret,
    /// The operator's own tenant, where the bot is registered: its token is asked there.
    pub tenant_id: String,
    /// Where Microsoft sends the browser back after a connect.
    pub callback: String,
    /// A stand-in: any `http(s)` `serviceUrl` is taken. Never in production.
    pub stand_in: bool,
}

impl std::fmt::Debug for Settings {
    /// Without the secret.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Settings")
            .field("login_url", &self.login_url)
            .field("app_id", &self.app_id)
            .field("tenant_id", &self.tenant_id)
            .finish_non_exhaustive()
    }
}

/// A channel of a team the bot is in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Channel {
    pub id: String,
    /// `None` for the team's General channel, which Teams does not name.
    pub name: Option<String>,
}

pub struct Teams {
    pub(crate) settings: Settings,
    pub(crate) client: reqwest::Client,
    /// The bot's own token for the Bot Connector and when it ends (ms).
    pub(crate) token: Mutex<Option<(Secret, i64)>>,
    pub(crate) keys: jwt::KeyCache,
}

/// Whether `id` is a tenant id: a GUID in lower case.
pub fn is_tenant_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_digit() || (b'a'..=b'f').contains(&b),
        })
}

/// Whether `id` looks like a Teams conversation or team id (`19:…@thread.tacv2`): printable,
/// bounded, with nothing that would change an address's path once encoded.
pub fn is_conversation_id(id: &str) -> bool {
    (3..=300).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b":@.-_;=".contains(&b))
}

impl Teams {
    pub fn new(mut settings: Settings) -> anyhow::Result<Self> {
        settings.login_url = settings.login_url.trim_end_matches('/').to_string();
        for u in [&settings.login_url, &settings.openid_url] {
            let parsed = url::Url::parse(u)?;
            let scheme_ok = parsed.scheme() == "https" || settings.stand_in;
            anyhow::ensure!(
                scheme_ok && parsed.host_str().is_some(),
                "a Microsoft address must be https with a host"
            );
        }
        anyhow::ensure!(
            is_tenant_id(&settings.app_id.to_ascii_lowercase()),
            "TEAMS_APP_ID is not an app id"
        );
        anyhow::ensure!(
            is_tenant_id(&settings.tenant_id.to_ascii_lowercase()),
            "TEAMS_TENANT_ID is not a tenant id"
        );
        settings.app_id = settings.app_id.to_ascii_lowercase();
        settings.tenant_id = settings.tenant_id.to_ascii_lowercase();
        // No redirect: the bot's token goes nowhere but the address it was meant for.
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("Tracklet")
            .build()?;
        Ok(Self {
            settings,
            client,
            token: Mutex::new(None),
            keys: jwt::KeyCache::default(),
        })
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// `url` as a Bot Connector address the bot's token may be sent to, ending in `/`; `None`
    /// when it is not one. Microsoft's hosts only (outside a stand-in), over https, on the default
    /// port, with no user name.
    pub fn service_url(&self, url: &str) -> Option<String> {
        if url.len() > 300 {
            return None;
        }
        let parsed = url::Url::parse(url).ok()?;
        if !parsed.username().is_empty() || parsed.password().is_some() {
            return None;
        }
        if parsed.query().is_some() || parsed.fragment().is_some() {
            return None;
        }
        let host = parsed.host_str()?.to_ascii_lowercase();
        let ok = if self.settings.stand_in {
            matches!(parsed.scheme(), "http" | "https")
        } else {
            parsed.scheme() == "https" && parsed.port().is_none() && microsoft_host(&host)
        };
        if !ok {
            return None;
        }
        let mut s = parsed.to_string();
        if !s.ends_with('/') {
            s.push('/');
        }
        Some(s)
    }
}

/// The hosts Teams' `serviceUrl` is known to name: Microsoft's Bot Connector for Teams, its
/// government clouds, and the Bot Framework's own.
fn microsoft_host(host: &str) -> bool {
    host == "smba.trafficmanager.net"
        || host.ends_with(".botframework.com")
        || host.ends_with(".teams.microsoft.com")
        || host.ends_with(".teams.microsoft.us")
}

#[async_trait]
impl Connect for Teams {
    /// Microsoft's sign-in for work and school accounts. `verifier` is sent as PKCE's challenge
    /// and, hashed differently, as the nonce the ID token must carry.
    fn begin_connect(&self, state: &str, verifier: &str) -> Result<String> {
        identity::authorize_url(&self.settings, state, verifier)
    }

    fn read_return(&self, query: &BTreeMap<String, String>) -> Returned {
        if query.contains_key("error") {
            return Returned::Waiting(
                "Microsoft did not sign you in: connect again to retry".into(),
            );
        }
        Returned::Back(ConnectReturn {
            code: query.get("code").cloned().unwrap_or_default(),
            ..Default::default()
        })
    }

    async fn finish_connect(&self, back: &ConnectReturn) -> Result<Connected> {
        let who = self.identify(&back.code, &back.verifier).await?;
        Ok(Connected {
            connection: ConnectionRef::new(Provider::Teams, who.tenant.clone()),
            account: who.organisation(),
            tokens: None,
        })
    }

    /// Nothing: no token is kept per connection.
    async fn release_tokens(&self, _tokens: &Tokens) -> Result<()> {
        Ok(())
    }

    /// Nothing at Microsoft: only the organisation's admin can remove the app from Teams. Its
    /// requests are ignored once the connection is gone.
    async fn disconnect(&self, _c: &ConnectionRef) -> Result<()> {
        Ok(())
    }
}

/// The connector, registered with what it has: connecting. Teams' requests come to the server's
/// Teams route, not to the generic webhook, and its channels are learnt from them, not listed.
pub fn registered(teams: Arc<Teams>) -> Registered {
    let mut r = Registered::bare(description());
    r.connect = Some(teams);
    r
}

/// What Teams is, for the screens and the server.
pub fn description() -> Description {
    Description {
        id: Provider::Teams,
        name: "Microsoft Teams",
        summary: "Send each team's news to the Teams channels it chooses. Your Microsoft 365 \
                  admin adds the Tracklet app to Teams; Tracklet sees a channel once the app is \
                  in its team.",
        sign_in: SignIn::Oauth,
        abilities: vec![],
        events: vec![],
        resources: Some(Resources {
            one: "channel",
            many: "channels",
            url: None,
            per_team: true,
            default_all: false,
        }),
        settings: vec!["TEAMS_APP_ID", "TEAMS_APP_SECRET", "TEAMS_TENANT_ID"],
        link_hosts: vec![],
        page: None,
        webhook_path: Some("/webhooks/teams/messages"),
        personal_grant: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn teams(stand_in: bool) -> Teams {
        Teams::new(Settings {
            login_url: "https://login.microsoftonline.com".into(),
            openid_url: "https://login.botframework.com/v1/.well-known/openidconfiguration".into(),
            app_id: "00000000-0000-0000-0000-0000000000AA".into(),
            app_secret: Secret::new("s".to_string()),
            tenant_id: "11111111-1111-1111-1111-111111111111".into(),
            callback: "https://tracklet.test/api/web/integrations/teams/callback".into(),
            stand_in,
        })
        .unwrap()
    }

    #[test]
    fn ids_are_checked() {
        assert!(is_tenant_id("72f988bf-86f1-41af-91ab-2d7cd011db47"));
        assert!(!is_tenant_id("72F988BF-86f1-41af-91ab-2d7cd011db47"));
        assert!(!is_tenant_id("72f988bf86f141af91ab2d7cd011db47"));
        assert!(is_conversation_id("19:abc123@thread.tacv2"));
        assert!(is_conversation_id(
            "19:abc@thread.tacv2;messageid=1700000000000"
        ));
        assert!(!is_conversation_id("19:abc/../x"));
        assert!(!is_conversation_id("19:abc?x=1"));
    }

    #[test]
    fn the_token_goes_only_to_microsofts_connector() {
        let t = teams(false);
        assert_eq!(
            t.service_url("https://smba.trafficmanager.net/emea")
                .as_deref(),
            Some("https://smba.trafficmanager.net/emea/")
        );
        assert!(
            t.service_url("https://smba.infra.gcc.teams.microsoft.com/x/")
                .is_some()
        );
        for bad in [
            "http://smba.trafficmanager.net/emea/",
            "https://smba.trafficmanager.net:8443/emea/",
            "https://evil.example/emea/",
            "https://smba.trafficmanager.net.evil.example/",
            "https://user@smba.trafficmanager.net/emea/",
            "https://smba.trafficmanager.net/emea/?x=1",
            "not a url",
        ] {
            assert!(t.service_url(bad).is_none(), "{bad}");
        }
        assert!(
            teams(true)
                .service_url("http://127.0.0.1:9/connector/")
                .is_some()
        );
    }

    #[test]
    fn app_and_tenant_ids_are_kept_in_lower_case() {
        let t = teams(false);
        assert_eq!(t.settings.app_id, "00000000-0000-0000-0000-0000000000aa");
    }
}
