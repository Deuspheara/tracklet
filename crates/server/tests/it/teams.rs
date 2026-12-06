//! Teams through the registry, against the stand-in (ADR 0035): an admin connects a Microsoft
//! organisation by signing in, and nothing of a token is kept; the bot's requests are taken only
//! with a good Bot Connector token, for a connected tenant, once; the bot learns a team's
//! standard channels when it is added and forgets them when it leaves; a team's news goes to the
//! channel it chose, as plain text.
use crate::support;

use connectors::fake::teams::{APP_ID, APP_SECRET, BOT_TENANT, FakeTeams};
use reqwest::Method;
use serde_json::{Value as J, json};
use server::config::TeamsConfig;
use sqlx::PgPool;
use std::time::Duration;
use support::{Srv, server, text};
use uuid::Uuid;

const TENANT: &str = "72f988bf-86f1-41af-91ab-2d7cd011db47";
const OTHER_TENANT: &str = "11111111-2222-4333-8444-555555555555";
const ADMIN_OID: &str = "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
const BOT: &str = "28:0000a11d-0000-4000-8000-000000000001";
const TEAM: &str = "19:team-eng@thread.tacv2";
const ENG: &str = "19:eng@thread.tacv2";
const PRIVATE: &str = "19:private@thread.tacv2";
const SHARED: &str = "19:shared@thread.tacv2";

struct Rig {
    srv: Srv,
    fake: FakeTeams,
    owner: String,
    ws: Uuid,
    team: Uuid,
}

async fn rig(pool: PgPool) -> Rig {
    let fake = FakeTeams::start().await.unwrap();
    let (login_url, openid_url) = (fake.login_url(), fake.openid_url());
    let (srv, mail) = server(pool, |c| {
        c.teams = Some(TeamsConfig {
            app_id: APP_ID.into(),
            app_secret: APP_SECRET.into(),
            tenant_id: BOT_TENANT.into(),
            login_url,
            openid_url,
            stand_in: true,
        });
    })
    .await;
    let owner = srv.sign_in(&mail, "ada@example.test").await;
    let body = json!({"name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG"});
    let (s, ws) = srv
        .call(Method::POST, "/workspaces", Some(&owner), Some(body))
        .await;
    assert_eq!(s, 200, "{ws}");
    fake.channel(TEAM, TEAM, None, "standard");
    fake.channel(TEAM, ENG, Some("eng"), "standard");
    fake.channel(TEAM, PRIVATE, Some("secret"), "private");
    fake.channel(TEAM, SHARED, Some("with-partner"), "shared");
    Rig {
        ws: text(&ws["id"]).parse().unwrap(),
        team: text(&ws["team_id"]).parse().unwrap(),
        srv,
        fake,
        owner,
    }
}

fn no_redirects() -> reqwest::Client {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap()
}

fn query(url: &str, key: &str) -> String {
    url::Url::parse(url)
        .unwrap()
        .query_pairs()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.into_owned())
        .unwrap_or_default()
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

impl Rig {
    async fn as_owner(&self, method: Method, path: &str, body: Option<J>) -> (u16, J) {
        let path = format!("/workspaces/{}{path}", self.ws);
        self.srv.call(method, &path, Some(&self.owner), body).await
    }

    /// Sign in with Microsoft as an admin of `tenant`; answers where the browser was sent back.
    async fn sign_in_with_microsoft(&self, tenant: &str) -> String {
        let (s, j) = self
            .as_owner(Method::POST, "/integrations/teams/connect", None)
            .await;
        assert_eq!(s, 200, "{j}");
        let url = text(&j["url"]);
        assert!(url.contains("scope=openid+profile"), "{url}");
        let code = self
            .fake
            .code_for(tenant, ADMIN_OID, "ada@contoso.com", &url);
        let back = format!(
            "{}/api/web/integrations/teams/callback?state={}&code={code}",
            self.srv.base,
            query(&url, "state")
        );
        let answer = no_redirects()
            .get(back)
            .header("cookie", format!("tl_session={}", self.owner))
            .send()
            .await
            .unwrap();
        answer.headers()["location"].to_str().unwrap().to_string()
    }

    async fn connect(&self) -> Uuid {
        let to = self.sign_in_with_microsoft(TENANT).await;
        assert!(
            to.contains("/settings/connections/teams?connected=contoso.com"),
            "{to}"
        );
        let (_, status) = self
            .as_owner(Method::GET, "/integrations/teams", None)
            .await;
        text(&status["connections"][0]["id"]).parse().unwrap()
    }

    /// An activity of `tenant` as Teams sends it, with `extra` fields.
    fn activity(&self, id: &str, tenant: &str, extra: J) -> J {
        let mut a = json!({
            "id": id,
            "channelId": "msteams",
            "serviceUrl": self.fake.service_url(),
            "recipient": {"id": BOT},
            "from": {"id": "29:someone"},
            "conversation": {"id": TEAM, "conversationType": "channel", "tenantId": tenant},
            "channelData": {"tenant": {"id": tenant}, "team": {"id": TEAM, "name": "Eng team"}},
        });
        for (k, v) in extra.as_object().unwrap() {
            if k == "channelData" {
                for (dk, dv) in v.as_object().unwrap() {
                    a["channelData"][dk] = dv.clone();
                }
            } else {
                a[k] = v.clone();
            }
        }
        a
    }

    fn channel_created(&self, id: &str, tenant: &str, channel: &str, name: &str) -> J {
        self.activity(
            id,
            tenant,
            json!({"type": "conversationUpdate", "channelData": {
                "eventType": "channelCreated", "channel": {"id": channel, "name": name},
            }}),
        )
    }

    /// Send `activity` with `token` (`None`: no token).
    async fn send(&self, activity: &J, token: Option<&str>) -> u16 {
        let mut r = self
            .srv
            .http
            .post(format!("{}/webhooks/teams/messages", self.srv.base))
            .header("content-type", "application/json");
        if let Some(t) = token {
            r = r.header("authorization", format!("Bearer {t}"));
        }
        r.body(activity.to_string())
            .send()
            .await
            .unwrap()
            .status()
            .as_u16()
    }

    /// Send `activity` with a good token.
    async fn post(&self, activity: &J) -> u16 {
        let token = self.fake.sign(&self.fake.claims());
        self.send(activity, Some(&token)).await
    }

    /// What the connection screen lists, and the names it shows.
    async fn listed(&self) -> (J, J) {
        let (_, status) = self
            .as_owner(Method::GET, "/integrations/teams", None)
            .await;
        (status["resources"].clone(), status["labels"].clone())
    }

    /// Wait for work done after the answer.
    async fn until_listed(&self, n: usize) -> J {
        for _ in 0..50 {
            let (r, _) = self.listed().await;
            if r.as_array().is_some_and(|a| a.len() == n) {
                return r;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        self.listed().await.0
    }

    async fn issue(&self, title: &str) {
        let (s, j) = self
            .srv
            .call(
                Method::POST,
                "/api/v1/issues",
                Some(&self.owner),
                Some(json!({"workspace": self.ws, "team": "ENG", "title": title})),
            )
            .await;
        assert_eq!(s, 200, "{j}");
    }

    async fn send_news(&self) {
        let now = now_ms();
        server::outgoing::run(&self.srv.state, now + 1_000)
            .await
            .unwrap();
        server::outgoing::run(&self.srv.state, now + 2_000)
            .await
            .unwrap();
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_teams_news_goes_to_the_channel_it_chose_while_the_bot_is_there(pool: PgPool) {
    let r = rig(pool.clone()).await;
    let c = r.connect().await;
    // Nothing of a token is kept for Teams.
    let tokens: i64 =
        sqlx::query_scalar("SELECT count(*) FROM connector_tokens WHERE connection_id = $1")
            .bind(c)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(tokens, 0);
    let (_, status) = r.as_owner(Method::GET, "/integrations/teams", None).await;
    assert_eq!(status["connector"]["resources"]["default_all"], false);
    assert_eq!(status["resources"], json!([]), "{status}");

    // The bot is added to a team: its standard channels are listed, never private or shared.
    let added = r.activity(
        "a-1",
        TENANT,
        json!({"type": "conversationUpdate", "membersAdded": [{"id": BOT}],
               "channelData": {"eventType": "teamMemberAdded"}}),
    );
    assert_eq!(r.post(&added).await, 200);
    let listed = r.until_listed(2).await;
    assert_eq!(listed, json!([ENG, TEAM]), "{listed}");
    let (_, labels) = r.listed().await;
    assert_eq!(labels[TEAM], "Eng team › General");
    assert_eq!(labels[ENG], "Eng team › eng");

    // A team chooses among them only.
    let path = format!("/integrations/teams/teams/{}/resources", r.team);
    for stray in [PRIVATE, SHARED, "19:unknown@thread.tacv2"] {
        let (s, j) = r
            .as_owner(Method::PUT, &path, Some(json!({"resources": [stray]})))
            .await;
        assert_eq!(s, 400, "{stray}: {j}");
    }
    let (s, j) = r
        .as_owner(Method::PUT, &path, Some(json!({"resources": [ENG]})))
        .await;
    assert_eq!(s, 200, "{j}");
    let routes: Vec<(String, String)> =
        sqlx::query_as("SELECT kind, url FROM webhooks WHERE workspace_id = $1")
            .bind(r.ws)
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(routes, vec![("chat".to_string(), ENG.to_string())]);

    // The team's news goes there, as text runs that Teams shows as written.
    let title = "**look** <at>General</at> [x](https://evil.example)";
    r.issue(title).await;
    r.send_news().await;
    let posts = r.fake.posts();
    assert_eq!(posts.len(), 1, "{posts:?}");
    assert_eq!(posts[0].0, ENG);
    let content = &posts[0].1["attachments"][0]["content"];
    assert_eq!(content["type"], "AdaptiveCard");
    assert_eq!(
        content["body"][1]["inlines"][0]["text"],
        format!("ENG-1 {title}")
    );
    assert_eq!(content["body"][1]["inlines"][0]["type"], "TextRun");
    assert!(
        text(&content["actions"][0]["url"]).ends_with("/app/acme/issue/ENG-1"),
        "{content}"
    );

    // The same request again is taken once; another tenant's is not this connection's.
    let created = r.channel_created("a-2", TENANT, "19:new@thread.tacv2", "new");
    assert_eq!(r.post(&created).await, 200);
    assert_eq!(r.listed().await.0.as_array().unwrap().len(), 3);
    let deleted = r.activity(
        "a-3",
        TENANT,
        json!({"type": "conversationUpdate", "channelData": {
            "eventType": "channelDeleted", "channel": {"id": "19:new@thread.tacv2"}}}),
    );
    assert_eq!(r.post(&deleted).await, 200);
    assert_eq!(r.post(&created).await, 200);
    let foreign = r.channel_created("a-4", OTHER_TENANT, "19:theirs@thread.tacv2", "theirs");
    assert_eq!(r.post(&foreign).await, 200);
    assert_eq!(r.listed().await.0, json!([ENG, TEAM]));
    // A private channel made later is not taken.
    let private = r.activity(
        "a-5",
        TENANT,
        json!({"type": "conversationUpdate", "channelData": {"eventType": "channelCreated",
               "channel": {"id": "19:p2@thread.tacv2", "name": "p2",
                           "membershipType": "private"}}}),
    );
    assert_eq!(r.post(&private).await, 200);
    assert_eq!(r.listed().await.0, json!([ENG, TEAM]));

    // The bot removed from the team: its channels go, and news is not posted there.
    let removed = r.activity(
        "a-6",
        TENANT,
        json!({"type": "conversationUpdate", "membersRemoved": [{"id": BOT}],
               "channelData": {"eventType": "teamMemberRemoved"}}),
    );
    assert_eq!(r.post(&removed).await, 200);
    assert_eq!(
        r.listed().await.0,
        json!([ENG]),
        "the team's choice is still known"
    );
    let (_, status) = r.as_owner(Method::GET, "/integrations/teams", None).await;
    assert_eq!(status["labels"], json!({}), "{status}");
    r.issue("after the bot left").await;
    r.send_news().await;
    assert_eq!(r.fake.posts().len(), 1);

    // A second organisation is refused while one is connected.
    let to = r.sign_in_with_microsoft(OTHER_TENANT).await;
    assert!(to.contains("problem="), "{to}");

    // Disconnecting forgets the channels and the routes with the connection.
    let (s, _) = r
        .as_owner(Method::DELETE, &format!("/integrations/teams/{c}"), None)
        .await;
    assert_eq!(s, 200);
    let left: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM teams_channels), (SELECT count(*) FROM webhooks)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(left, (0, 0), "channels and routes left");
    // Its requests are then ignored.
    let again = r.channel_created("a-7", TENANT, ENG, "eng");
    assert_eq!(r.post(&again).await, 200);
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM teams_channels")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(kept, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn only_requests_with_the_bot_connectors_token_are_taken(pool: PgPool) {
    let r = rig(pool).await;
    r.connect().await;
    let good = r.fake.claims();
    let with = |k: &str, v: J| {
        let mut c = good.clone();
        c[k] = v;
        c
    };
    let refused = [
        ("no token", None),
        ("bad signature", Some(r.fake.sign_as_stranger(&good))),
        (
            "wrong audience",
            Some(r.fake.sign(&with("aud", json!("another-bot")))),
        ),
        (
            "wrong issuer",
            Some(
                r.fake
                    .sign(&with("iss", json!("https://sts.windows.net/x/"))),
            ),
        ),
        (
            "expired",
            Some(r.fake.sign(&with("exp", json!(now_ms() / 1000 - 3600)))),
        ),
        (
            "another service address",
            Some(
                r.fake
                    .sign(&with("serviceurl", json!("https://elsewhere.test/"))),
            ),
        ),
        (
            "another algorithm",
            Some(
                r.fake
                    .sign_with_header(&json!({"alg": "none", "kid": "fake-key-1"}), &good),
            ),
        ),
    ];
    for (i, (why, token)) in refused.iter().enumerate() {
        let a = r.channel_created(&format!("bad-{i}"), TENANT, ENG, "eng");
        assert_eq!(r.send(&a, token.as_deref()).await, 401, "{why}");
    }
    // Not Teams: the key is not endorsed for that channel.
    let mut slack = r.channel_created("bad-x", TENANT, ENG, "eng");
    slack["channelId"] = json!("slack");
    assert_eq!(r.post(&slack).await, 403);
    // A wrong tenant: taken (`200`, Teams must not retry) and ignored.
    let foreign = r.channel_created("other-1", OTHER_TENANT, ENG, "eng");
    assert_eq!(r.post(&foreign).await, 200);
    assert_eq!(r.listed().await.0, json!([]));
    // Nothing above was taken; the same request with a good token is.
    let a = r.channel_created("good-1", TENANT, ENG, "eng");
    assert_eq!(r.post(&a).await, 200);
    assert_eq!(r.listed().await.0, json!([ENG]));
    // The keys were read once for all of these.
    assert_eq!(r.fake.key_reads(), 1);
}
