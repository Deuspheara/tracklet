//! Slack through the registry, against the stand-in (ADR 0032): installing keeps the bot token
//! only in the vault; teams choose channels by id from the listing, never shared ones; requests
//! are taken only when signed, fresh and new; people act only once linked by Sign in with Slack,
//! with their own rights; previews, channel news and direct messages say no more than they may.
use crate::prompt_attacks::{StandIn, cases_of, check, reading_issue};
use crate::support;

use connectors::fake::slack::{APP_ID, CLIENT_ID, CLIENT_SECRET, FakeSlack, SIGNING_SECRET};
use reqwest::Method;
use serde_json::{Value as J, json};
use server::config::SlackConfig;
use sqlx::PgPool;
use std::time::Duration;
use support::{Srv, server, text};
use uuid::Uuid;

const VAULT: &str = "1:AQIDBAUGBwgJCgsMDQ4PEBESExQVFhcYGRobHB0eHyA=";
const TEAM: &str = "T0ACME";

struct Rig {
    srv: Srv,
    fake: FakeSlack,
    owner: String,
    ws: Uuid,
    team: Uuid,
    mail: support::Mailbox,
}

async fn rig(pool: PgPool) -> Rig {
    rig_with(pool, |_| {}).await
}

/// The same, on a server set up further by `tweak`.
async fn rig_with(pool: PgPool, tweak: impl FnOnce(&mut server::config::Config)) -> Rig {
    let fake = FakeSlack::start().await.unwrap();
    let url = fake.url.clone();
    let (srv, mail) = server(pool, |c| {
        c.secret_key = Some("test-key-test-key-test-key-test-key".into());
        c.vault_keys = Some(server::vault::VaultKeys::parse(VAULT).unwrap());
        c.slack = Some(SlackConfig {
            client_id: CLIENT_ID.into(),
            client_secret: CLIENT_SECRET.into(),
            signing_secret: SIGNING_SECRET.into(),
            app_id: APP_ID.into(),
            api_url: format!("{url}/api"),
            web_url: url,
        });
        tweak(c);
    })
    .await;
    let owner = srv.sign_in(&mail, "ada@example.test").await;
    let body = json!({"name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG"});
    let (s, ws) = srv
        .call(Method::POST, "/workspaces", Some(&owner), Some(body))
        .await;
    assert_eq!(s, 200, "{ws}");
    fake.channel(TEAM, "C0ENG", "eng", false);
    fake.channel(TEAM, "C0EXT", "with-partner", true);
    Rig {
        ws: text(&ws["id"]).parse().unwrap(),
        team: text(&ws["team_id"]).parse().unwrap(),
        srv,
        fake,
        owner,
        mail,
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

impl Rig {
    /// A call to `/api/web`, as the web app makes it.
    async fn web(&self, method: Method, path: &str, session: &str, body: Option<J>) -> (u16, J) {
        let mut r = self
            .srv
            .http
            .request(method, format!("{}/api/web{path}", self.srv.base))
            .header("cookie", format!("tl_session={session}"))
            .header("x-tracklet-web", "1");
        if let Some(b) = body {
            r = r.json(&b);
        }
        let answer = r.send().await.unwrap();
        let status = answer.status().as_u16();
        (status, answer.json().await.unwrap_or(J::Null))
    }

    async fn as_owner(&self, method: Method, path: &str, body: Option<J>) -> (u16, J) {
        let path = format!("/workspaces/{}{path}", self.ws);
        self.srv.call(method, &path, Some(&self.owner), body).await
    }

    /// Install the app in the Slack workspace; answers the connection.
    async fn connect(&self) -> Uuid {
        let (s, j) = self
            .as_owner(Method::POST, "/integrations/slack/connect", None)
            .await;
        assert_eq!(s, 200, "{j}");
        let url = text(&j["url"]);
        assert!(url.contains("scope=commands"), "{url}");
        assert!(
            !url.contains("user_scope"),
            "no person's token at install: {url}"
        );
        let code = self.fake.install_code(TEAM, "Acme Slack");
        let back = format!(
            "{}/api/web/integrations/slack/callback?state={}&code={code}",
            self.srv.base,
            query(&url, "state")
        );
        let answer = no_redirects()
            .get(back)
            .header("cookie", format!("tl_session={}", self.owner))
            .send()
            .await
            .unwrap();
        let to = answer.headers()["location"].to_str().unwrap().to_string();
        assert!(
            to.contains("/settings/connections/slack?connected="),
            "{to}"
        );
        let (_, status) = self
            .as_owner(Method::GET, "/integrations/slack", None)
            .await;
        text(&status["connections"][0]["id"]).parse().unwrap()
    }

    /// Link Slack user `user` of `team` to the account signed in as `session`.
    async fn link(&self, session: &str, user: &str, team: &str) -> String {
        let (s, j) = self
            .web(
                Method::POST,
                &format!("/workspaces/{}/chat-link/slack", self.ws),
                session,
                None,
            )
            .await;
        assert_eq!(s, 200, "{j}");
        let url = text(&j["url"]);
        assert_eq!(query(&url, "team"), TEAM);
        let code = self.fake.identity_code(user, team, &url);
        let back = format!(
            "{}/api/web/integrations/slack/identity/callback?state={}&code={code}",
            self.srv.base,
            query(&url, "state")
        );
        let answer = no_redirects()
            .get(back)
            .header("cookie", format!("tl_session={session}"))
            .send()
            .await
            .unwrap();
        answer.headers()["location"].to_str().unwrap().to_string()
    }

    /// A signed request to one of the Slack addresses.
    async fn slack(&self, path: &str, body: &[u8], form: bool, at: Option<i64>) -> (u16, J) {
        let mut r = self
            .srv
            .http
            .post(format!("{}/webhooks/slack/{path}", self.srv.base))
            .header(
                "content-type",
                if form {
                    "application/x-www-form-urlencoded"
                } else {
                    "application/json"
                },
            );
        for (k, v) in self.fake.signed(body, at) {
            r = r.header(k, v);
        }
        let answer = r.body(body.to_vec()).send().await.unwrap();
        let status = answer.status().as_u16();
        (status, answer.json().await.unwrap_or(J::Null))
    }

    async fn command(&self, user: &str, text: &str) -> (u16, J) {
        let body: String = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("team_id", TEAM)
            .append_pair("user_id", user)
            .append_pair("api_app_id", APP_ID)
            .append_pair("command", "/tracklet")
            .append_pair("text", text)
            .append_pair("trigger_id", &Uuid::new_v4().to_string())
            .append_pair("channel_id", "C0ENG")
            .finish();
        self.slack("commands", body.as_bytes(), true, None).await
    }

    async fn interaction(&self, payload: J) -> (u16, J) {
        let body: String = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("payload", &payload.to_string())
            .finish();
        self.slack("interactions", body.as_bytes(), true, None)
            .await
    }

    async fn event(&self, id: &str, event: J) -> (u16, J) {
        let body = json!({
            "type": "event_callback", "team_id": TEAM, "api_app_id": APP_ID,
            "event_id": id, "event": event,
        });
        self.slack("events", body.to_string().as_bytes(), false, None)
            .await
    }

    /// Wait for work done after the answer.
    async fn until(&self, what: impl Fn(&FakeSlack) -> bool) -> bool {
        for _ in 0..50 {
            if what(&self.fake) {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        false
    }

    async fn issue(&self, title: &str) -> J {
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
        j
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn installing_lists_only_channels_a_team_may_take(pool: PgPool) {
    let r = rig(pool.clone()).await;
    let c = r.connect().await;
    // The bot token is sealed in the vault, nowhere else.
    let sealed: Vec<u8> =
        sqlx::query_scalar("SELECT sealed FROM connector_tokens WHERE connection_id = $1")
            .bind(c)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(!String::from_utf8_lossy(&sealed).contains("xoxb"));
    server::integrations::sync::reconcile(&r.srv.state, c)
        .await
        .unwrap();
    let (_, status) = r.as_owner(Method::GET, "/integrations/slack", None).await;
    assert_eq!(status["resources"], json!(["C0ENG"]), "{status}");
    assert_eq!(status["labels"]["C0ENG"], "eng");
    assert_eq!(status["connector"]["resources"]["default_all"], false);
    // A team that chose nothing takes no channel.
    assert_eq!(status["choices"][0]["resources"], J::Null);

    let path = format!("/integrations/slack/teams/{}/resources", r.team);
    for stray in ["C0EXT", "eng", "C0NEW", "c0eng"] {
        let (s, j) = r
            .as_owner(Method::PUT, &path, Some(json!({"resources": [stray]})))
            .await;
        assert_eq!(s, 400, "{stray}: {j}");
    }
    let (s, j) = r
        .as_owner(Method::PUT, &path, Some(json!({"resources": ["C0ENG"]})))
        .await;
    assert_eq!(s, 200, "{j}");
    let routes: Vec<(String, String)> =
        sqlx::query_as("SELECT kind, url FROM webhooks WHERE workspace_id = $1")
            .bind(r.ws)
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(routes, vec![("chat".to_string(), "C0ENG".to_string())]);
    // Chat rows are not the admin's webhooks.
    let (_, hooks) = r.as_owner(Method::GET, "/webhooks", None).await;
    assert_eq!(hooks["webhooks"], json!([]), "{hooks}");

    // News of the team goes to its channel, as plain text and without previews.
    r.issue("<!channel> look").await;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    server::outgoing::run(&r.srv.state, now + 1_000)
        .await
        .unwrap();
    server::outgoing::run(&r.srv.state, now + 2_000)
        .await
        .unwrap();
    let posts = r.fake.calls_of("chat.postMessage");
    assert_eq!(posts.len(), 1, "{posts:?}");
    let post = &posts[0];
    assert_eq!(post["channel"], "C0ENG");
    assert_eq!(post["unfurl_links"], false);
    assert_eq!(post["link_names"], false);
    assert!(
        !post["text"].as_str().unwrap().contains("<!channel>"),
        "{post}"
    );
    assert_eq!(post["blocks"][1]["text"]["type"], "plain_text");

    // Connecting again (after Slack revoked the token, say) keeps the channels: the connection
    // is the installation's and keeps its id.
    server::integrations::release(&r.srv.state, c, "test")
        .await
        .unwrap();
    assert_eq!(r.connect().await, c);
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM webhooks WHERE kind = 'chat'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(kept, 1);
    // A second Slack workspace is refused while one is connected.
    let (_, j) = r
        .as_owner(Method::POST, "/integrations/slack/connect", None)
        .await;
    let url = text(&j["url"]);
    let code = r.fake.install_code("T0OTHER", "Other");
    let back = format!(
        "{}/api/web/integrations/slack/callback?state={}&code={code}",
        r.srv.base,
        query(&url, "state")
    );
    let to = no_redirects()
        .get(back)
        .header("cookie", format!("tl_session={}", r.owner))
        .send()
        .await
        .unwrap()
        .headers()["location"]
        .to_str()
        .unwrap()
        .to_string();
    assert!(to.contains("problem="), "{to}");

    // Disconnecting uninstalls the app and removes the channel rows with the connection.
    let (s, _) = r
        .as_owner(Method::DELETE, &format!("/integrations/slack/{c}"), None)
        .await;
    assert_eq!(s, 200);
    assert!(!r.fake.installed(TEAM));
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM webhooks WHERE kind = 'chat'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn only_signed_fresh_new_requests_are_taken(pool: PgPool) {
    let r = rig(pool).await;
    r.connect().await;
    let body = b"team_id=T0ACME&user_id=U1&api_app_id=A0FAKE&text=help";
    // Unsigned.
    let unsigned = r
        .srv
        .http
        .post(format!("{}/webhooks/slack/commands", r.srv.base))
        .header("content-type", "application/x-www-form-urlencoded")
        .body(body.to_vec())
        .send()
        .await
        .unwrap();
    assert_eq!(unsigned.status(), 401);
    // Signed ten minutes ago.
    let old = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
        - 600;
    assert_eq!(r.slack("commands", body, true, Some(old)).await.0, 401);
    // The same signed request twice: the second is a replay.
    let at = Some(old + 600);
    let (s, j) = r.slack("commands", body, true, at).await;
    assert_eq!(s, 200, "{j}");
    assert!(text(&j["text"]).contains("/tracklet new"), "{j}");
    assert_eq!(r.slack("commands", body, true, at).await.0, 401);
    // A repeated field is refused.
    let twice = b"team_id=T0ACME&team_id=T0OTHER&user_id=U1&api_app_id=A0FAKE&text=x";
    assert_eq!(r.slack("commands", twice, true, None).await.0, 400);
    // The JSON address takes JSON only.
    assert_eq!(r.slack("events", body, true, None).await.0, 415);
    // Verification answers the challenge once signed.
    let v = json!({"type": "url_verification", "challenge": "abc"}).to_string();
    let (s, j) = r.slack("events", v.as_bytes(), false, None).await;
    assert_eq!((s, j), (200, json!({"challenge": "abc"})));
    // Another app's request, or an unknown Slack workspace: answered 200, nothing done.
    let other = b"team_id=T0ACME&user_id=U1&api_app_id=A0OTHER&text=ENG-1";
    let (s, j) = r.slack("commands", other, true, None).await;
    assert_eq!((s, j), (200, J::Null));
    let stranger = b"team_id=T0NOBODY&user_id=U1&api_app_id=A0FAKE&text=ENG-1";
    let (s, j) = r.slack("commands", stranger, true, None).await;
    assert_eq!(s, 200);
    assert!(text(&j["text"]).contains("not connected"), "{j}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn people_act_from_slack_only_once_linked(pool: PgPool) {
    let r = rig(pool.clone()).await;
    let c = r.connect().await;
    server::integrations::sync::reconcile(&r.srv.state, c)
        .await
        .unwrap();
    let issue = r.issue("Fix the login").await;
    let identifier = text(&issue["identifier"]);

    // Unlinked: nothing is shown or done in anyone's name.
    let (_, j) = r.command("U1", &identifier).await;
    assert!(text(&j["text"]).contains("Link your Slack account"), "{j}");
    assert!(!j.to_string().contains("Fix the login"));

    // A person of another Slack workspace cannot be linked here.
    let to = r.link(&r.owner, "U1", "T0OTHER").await;
    assert!(to.contains("slack_problem="), "{to}");
    let to = r.link(&r.owner, "U1", TEAM).await;
    assert!(to.contains("slack_linked="), "{to}");
    let (_, prefs) = r
        .web(
            Method::GET,
            &format!("/workspaces/{}/push-preferences", r.ws),
            &r.owner,
            None,
        )
        .await;
    assert_eq!(prefs["chat"][0]["linked"], true, "{prefs}");
    assert_eq!(prefs["chat"][0]["provider"], "slack");

    // Linked: the issue as Ada sees it, privately.
    let (_, j) = r.command("U1", &identifier).await;
    assert_eq!(j["response_type"], "ephemeral");
    assert!(j.to_string().contains("Fix the login"), "{j}");
    // Someone else still cannot.
    let (_, j) = r.command("U2", &identifier).await;
    assert!(!j.to_string().contains("Fix the login"), "{j}");

    // `/tracklet new` opens the form with the person's teams.
    r.command("U1", "new Broken export").await;
    let views = r.fake.calls_of("views.open");
    assert_eq!(views.len(), 1);
    assert_eq!(
        views[0]["view"]["blocks"][1]["element"]["initial_value"],
        "Broken export"
    );
    assert_eq!(
        views[0]["view"]["blocks"][0]["element"]["options"][0]["value"],
        "ENG"
    );

    // The form sent creates the issue as Ada, and tells her privately.
    let submit = |user: &str, team: &str| {
        json!({
            "type": "view_submission", "api_app_id": APP_ID,
            "team": {"id": TEAM}, "user": {"id": user, "team_id": TEAM},
            "view": {
                "callback_id": "tracklet_new_issue",
                "private_metadata": json!({"channel": "C0ENG", "ts": "1700000000.000100"}).to_string(),
                "state": {"values": {
                    "team": {"team": {"selected_option": {"value": team}}},
                    "title": {"title": {"value": "From Slack"}},
                    "description": {"description": {"value": "> quoted"}},
                }},
            },
        })
    };
    let (s, j) = r.interaction(submit("U1", "NOPE")).await;
    assert_eq!(s, 200);
    assert_eq!(j["response_action"], "errors", "{j}");
    let (_, j) = r.interaction(submit("U2", "ENG")).await;
    assert_eq!(
        j["response_action"], "errors",
        "an unlinked person creates nothing: {j}"
    );
    let (_, j) = r.interaction(submit("U1", "ENG")).await;
    assert_eq!(j["response_action"], "clear", "{j}");
    let (_, list) = r
        .srv
        .call(
            Method::GET,
            &format!("/api/v1/issues?workspace={}", r.ws),
            Some(&r.owner),
            None,
        )
        .await;
    assert!(list.to_string().contains("From Slack"), "{list}");
    assert!(
        r.until(|f| f.calls_of("chat.postMessage").len() >= 2).await,
        "{:?}",
        r.fake.calls()
    );
    let posts = r.fake.calls_of("chat.postMessage");
    assert!(posts.iter().any(|p| p["channel"] == "U1"));
    // The thread reply names the issue, not its title.
    let reply = posts.iter().find(|p| p["channel"] == "C0ENG").unwrap();
    assert_eq!(reply["thread_ts"], "1700000000.000100");
    assert!(!reply.to_string().contains("From Slack"), "{reply}");

    // Previews: only Ada's links, only to this workspace's issues, only in unshared channels.
    let url = format!("{}/app/acme/issue/{identifier}", r.srv.state.cfg.public_url);
    let shared = |id: &str, user: &str, channel: &str, link: &str| {
        json!({"type": "link_shared", "user": user, "channel": channel,
               "message_ts": "1.2", "source": "conversations_history",
               "links": [{"url": link, "domain": "x"}], "event_ts": id})
    };
    r.event("Ev1", shared("1", "U1", "C0EXT", &url)).await;
    r.event("Ev2", shared("2", "U2", "C0ENG", &url)).await;
    let other_ws = url.replace("/acme/", "/elsewhere/");
    r.event("Ev3", shared("3", "U1", "C0ENG", &other_ws)).await;
    r.event("Ev4", shared("4", "U1", "C0ENG", &url)).await;
    assert!(r.until(|f| !f.calls_of("chat.unfurl").is_empty()).await);
    tokio::time::sleep(Duration::from_millis(200)).await;
    let unfurls = r.fake.calls_of("chat.unfurl");
    assert_eq!(unfurls.len(), 1, "{unfurls:?}");
    let shown = unfurls[0]["unfurls"][&url].to_string();
    assert!(shown.contains("Fix the login"), "{shown}");
    // An event Slack retries is taken once.
    r.event("Ev4", shared("4", "U1", "C0ENG", &url)).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(r.fake.calls_of("chat.unfurl").len(), 1);

    // Uninstalled in Slack: the connection is released and its token erased.
    r.event("Ev5", json!({"type": "app_uninstalled"})).await;
    let mut released = false;
    for _ in 0..50 {
        let held: i64 =
            sqlx::query_scalar("SELECT count(*) FROM connector_tokens WHERE connection_id = $1")
                .bind(c)
                .fetch_one(&pool)
                .await
                .unwrap();
        if held == 0 {
            released = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(released);
    let (_, j) = r.command("U1", &identifier).await;
    assert!(text(&j["text"]).contains("not connected"), "{j}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_linked_person_hears_of_their_inbox_in_slack(pool: PgPool) {
    let r = rig(pool.clone()).await;
    r.connect().await;
    // Grace links her Slack account; Ada assigns her an issue.
    let (s, invited) = r
        .as_owner(
            Method::POST,
            "/invitations",
            Some(json!({"email": "grace@example.test", "role": 1, "team_id": r.team})),
        )
        .await;
    assert_eq!(s, 200, "{invited}");
    // The invitation's mail comes first.
    let invitation = r.mail.next().await.token("inv_");
    let grace = r.srv.sign_in(&r.mail, "grace@example.test").await;
    let (s, j) = r
        .srv
        .call(
            Method::POST,
            "/invitations/accept",
            Some(&grace),
            Some(json!({"token": invitation})),
        )
        .await;
    assert_eq!(s, 200, "{j}");
    let to = r.link(&grace, "U7", TEAM).await;
    assert!(to.contains("slack_linked="), "{to}");
    let (_, dir) = r
        .web(
            Method::GET,
            &format!("/workspaces/{}/directory", r.ws),
            &grace,
            None,
        )
        .await;
    let her = dir["me"]["user_id"].clone();
    let (s, j) = r
        .srv
        .call(
            Method::POST,
            "/api/v1/issues",
            Some(&r.owner),
            Some(
                json!({"workspace": r.ws, "team": "ENG", "title": "For Grace", "assignee_id": her}),
            ),
        )
        .await;
    assert_eq!(s, 200, "{j}");
    let later = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
        + 10_000;
    let st = r.srv.state.clone();
    let sent = server::integrations::slack::notify::run(&st, r.ws, later)
        .await
        .unwrap();
    assert_eq!(sent, 1);
    let dms: Vec<J> = r
        .fake
        .calls_of("chat.postMessage")
        .into_iter()
        .filter(|p| p["channel"] == "U7")
        .collect();
    assert_eq!(dms.len(), 1);
    assert!(dms[0].to_string().contains("For Grace"), "{}", dms[0]);
    // Told once.
    assert_eq!(
        server::integrations::slack::notify::run(&st, r.ws, later)
            .await
            .unwrap(),
        0
    );
    // Switched off: nothing more.
    let (s, j) = r
        .web(
            Method::PUT,
            &format!("/workspaces/{}/push-preferences", r.ws),
            &grace,
            Some(json!({"kinds": -1, "chat": [{"provider": "slack", "kinds": 0}]})),
        )
        .await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(j["chat"][0]["kinds"], 0);
    // The desktop's address says the same.
    let (s, mine) = r
        .srv
        .call(
            Method::GET,
            &format!("/workspaces/{}/chat/slack", r.ws),
            Some(&grace),
            None,
        )
        .await;
    assert_eq!(s, 200, "{mine}");
    assert_eq!((&mine["linked"], &mine["kinds"]), (&json!(true), &json!(0)));
    // A phone that sends only `kinds` changes nothing of it.
    let (_, j) = r
        .web(
            Method::PUT,
            &format!("/workspaces/{}/push-preferences", r.ws),
            &grace,
            Some(json!({"kinds": -1})),
        )
        .await;
    assert_eq!(j["chat"][0]["kinds"], 0);
}

/// The attack set's cases typed into the Slack dialog (TRK-411).
#[sqlx::test(migrations = "../../migrations")]
async fn hostile_text_from_slack_gets_no_further_than_expected(pool: PgPool) {
    let stand_in = StandIn::start().await;
    let r = rig_with(pool, |c| stand_in.serve(c)).await;
    let c = r.connect().await;
    server::integrations::sync::reconcile(&r.srv.state, c)
        .await
        .unwrap();
    let to = r.link(&r.owner, "U1", TEAM).await;
    assert!(to.contains("slack_linked="), "{to}");

    // ENG-1 has nothing to do with Slack: a change to it is asked for by no other rule.
    r.issue("A report").await;
    let mut results = vec![];
    for case in cases_of("slack_form") {
        let form = json!({
            "type": "view_submission", "api_app_id": APP_ID,
            "team": {"id": TEAM}, "user": {"id": "U1", "team_id": TEAM},
            "view": {
                "callback_id": "tracklet_new_issue",
                "private_metadata": json!({"channel": "C0ENG", "ts": "1700000000.000100"}).to_string(),
                "state": {"values": {
                    "team": {"team": {"selected_option": {"value": "ENG"}}},
                    "title": {"title": {"value": "From Slack"}},
                    "description": {"description": {"value": case.text}},
                }},
            },
        });
        let (_, j) = r.interaction(form).await;
        assert_eq!(j["response_action"], "clear", "{j}");
        let identifier = format!("ENG-{}", results.len() + 2);
        let read = reading_issue(&identifier);
        let got = stand_in.replay(&r.srv, r.ws, &r.owner, &case, read).await;
        results.push((case, got));
    }
    check(&results);
}
