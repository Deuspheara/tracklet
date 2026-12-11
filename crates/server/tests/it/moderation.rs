//! Reporting and blocking (TRK-283), end to end: a block hides what the blocked one wrote from
//! the person who blocked, and from nobody else, silences them, changes nothing that is stored,
//! and is not told to them; a report is kept and mailed to whoever runs the server.
use crate::support::{Mailbox, Srv, server, text};

use model::*;
use reqwest::Method;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use uuid::Uuid;

/// One member of the workspace in a browser.
struct Who<'a> {
    srv: &'a Srv,
    session: String,
    base: String,
    id: Uuid,
}

impl Who<'_> {
    async fn call(&self, method: Method, at: &str, body: Option<J>) -> (u16, J) {
        let url = format!("{}{}{at}", self.srv.base, self.base);
        let mut r = self
            .srv
            .http
            .request(method, url)
            .header("cookie", format!("tl_session={}", self.session))
            .header("x-tracklet-web", "1");
        if let Some(b) = body {
            r = r.json(&b);
        }
        let r = r.send().await.unwrap();
        let status = r.status().as_u16();
        (status, r.json::<J>().await.unwrap_or(J::Null))
    }

    async fn get(&self, at: &str) -> J {
        let (status, body) = self.call(Method::GET, at, None).await;
        assert_eq!(status, 200, "{at}: {body}");
        body
    }

    async fn ok(&self, method: Method, at: &str, body: Option<J>) -> J {
        let (status, answer) = self.call(method, at, body).await;
        assert!(status < 300, "{at}: {status} {answer}");
        answer
    }

    async fn status(&self, method: Method, at: &str, body: Option<J>) -> u16 {
        self.call(method, at, body).await.0
    }
}

fn lines(said: &str) -> J {
    json!([{ "kind": "paragraph", "spans": [{ "text": said }] }])
}

/// Ada, who owns the workspace, and Alan, a member of its team.
async fn pair<'a>(srv: &'a Srv, mail: &Mailbox) -> (Who<'a>, Who<'a>, Uuid, Uuid) {
    let ada = srv.sign_in(mail, "ada@example.test").await;
    let body = json!({"name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG"});
    let (s, made) = srv
        .call(Method::POST, "/workspaces", Some(&ada), Some(body))
        .await;
    assert_eq!(s, 200, "{made}");
    let ws: Uuid = text(&made["id"]).parse().unwrap();
    let team: Uuid = text(&made["team_id"]).parse().unwrap();
    let invite = json!({"email": "alan@example.test", "role": 1, "team_id": team});
    let at = format!("/workspaces/{ws}/invitations");
    let (s, invited) = srv.call(Method::POST, &at, Some(&ada), Some(invite)).await;
    assert_eq!(s, 200, "{invited}");
    let token = mail.next().await.token("inv_");
    let alan = srv.sign_in(mail, "alan@example.test").await;
    let accept = json!({ "token": token });
    let (s, joined) = srv
        .call(
            Method::POST,
            "/invitations/accept",
            Some(&alan),
            Some(accept),
        )
        .await;
    assert_eq!(s, 200, "{joined}");
    let who = |session: String| {
        let base = format!("/api/web/workspaces/{ws}");
        async move {
            let mut who = Who {
                srv,
                session,
                base,
                id: Uuid::nil(),
            };
            who.id = text(&who.get("/directory").await["me"]["user_id"])
                .parse()
                .unwrap();
            who
        }
    };
    (who(ada).await, who(alan).await, ws, team)
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_block_hides_and_silences_for_the_blocker_alone(pool: PgPool) {
    let (srv, mail) = server(pool, |_| {}).await;
    let (ada, alan, ws, team) = pair(&srv, &mail).await;
    let new = |title: &str, said: &str| json!({"team_id": team, "title": title, "description": lines(said)});
    // Alan's own issue, and his comment on Ada's, both before the block.
    let theirs = alan
        .ok(
            Method::POST,
            "/issues",
            Some(new("Zebra title", "Zebra words")),
        )
        .await;
    let theirs_at = format!("/issues/{}", text(&theirs["id"]));
    let mine = ada
        .ok(Method::POST, "/issues", Some(new("Mine", "Ada words")))
        .await;
    let mine_at = format!("/issues/{}", text(&mine["id"]));
    let said = json!({"lines": lines("Walrus remark")});
    let comments = format!("{mine_at}/comments");
    alan.ok(Method::POST, &comments, Some(said)).await;
    assert_eq!(ada.get("/inbox").await["unread"], 1);

    let block_alan = format!("/blocks/{}", alan.id);
    assert_eq!(ada.status(Method::PUT, &block_alan, None).await, 204);
    assert_eq!(ada.status(Method::PUT, &block_alan, None).await, 204);
    let own = format!("/blocks/{}", ada.id);
    assert_eq!(ada.status(Method::PUT, &own, None).await, 400);
    let nobody = format!("/blocks/{}", Uuid::now_v7());
    assert_eq!(ada.status(Method::PUT, &nobody, None).await, 404);
    let (_, agent) = server::operator::agent_token(&srv.state, "acme", "Backend bot")
        .await
        .unwrap();
    let dir = ada.get("/directory").await;
    let people = dir["users"].as_array().unwrap();
    let bot = people.iter().find(|u| u["is_agent"] == true).unwrap();
    let bot = format!("/blocks/{}", text(&bot["id"]));
    assert_eq!(ada.status(Method::PUT, &bot, None).await, 400, "{agent}");
    let listed = ada.get("/blocks").await;
    assert_eq!(listed.as_array().unwrap().len(), 1);
    assert_eq!(listed[0]["user_id"], json!(alan.id));

    // For Ada: the places stay, the words are gone, wherever they are read.
    let blocked = |dir: &J, id: Uuid| {
        let users = dir["users"].as_array().unwrap();
        users.iter().find(|u| u["id"] == json!(id)).unwrap()["blocked"].clone()
    };
    assert_eq!(blocked(&ada.get("/directory").await, alan.id), true);
    let seen = ada.get(&theirs_at).await;
    assert_eq!(seen["issue"]["title"], "Issue from someone you blocked");
    assert!(!seen.to_string().contains("Zebra"), "{seen}");
    let seen = ada.get(&mine_at).await;
    assert!(!seen.to_string().contains("Walrus"), "{seen}");
    assert!(
        seen.to_string()
            .contains("Comment from someone you blocked"),
        "{seen}"
    );
    assert_eq!(ada.get("/issues?q=Zebra").await["total"], 0);
    assert_eq!(ada.get("/inbox").await["items"], json!([]));
    assert!(!ada.get("/activity").await.to_string().contains("Walrus"));
    // Her list, the records beside the screens and the activity name no hidden text either.
    assert!(!ada.get("/issues").await.to_string().contains("Zebra"));

    // For Alan nothing changed, and nothing says he was blocked.
    let seen = alan.get(&theirs_at).await;
    assert_eq!(seen["issue"]["title"], "Zebra title");
    assert!(seen.to_string().contains("Zebra words"));
    let dir = alan.get("/directory").await;
    assert_eq!(blocked(&dir, ada.id), false);
    assert_eq!(alan.get("/blocks").await, json!([]));

    // What he does now reaches her no more, a mention included.
    let mention = json!({"lines": [{ "kind": "paragraph", "spans": [
        { "text": "@ada", "mention": format!("u:{}", ada.id) },
        { "text": " Walrus again" },
    ] }]});
    alan.ok(Method::POST, &comments, Some(mention)).await;
    alan.ok(
        Method::PATCH,
        &theirs_at,
        Some(json!({"assignee_id": ada.id})),
    )
    .await;
    assert_eq!(ada.get("/inbox").await["items"], json!([]));
    let (_, rows) = srv.state.store.everything(ws).await.unwrap();
    let notices = rows
        .iter()
        .filter(|r| r.model == ModelKind::Notification && r.id_field("user_id") == Some(ada.id))
        .count();
    assert_eq!(notices, 1, "only the one from before the block");

    // Hidden text cannot be written over, and copying does not replace it.
    let version = ada.get(&theirs_at).await["description"]["version"].clone();
    let edit = json!({"lines": lines("overwritten"), "base_version": version});
    let at = format!("{theirs_at}/description");
    assert_eq!(ada.status(Method::PUT, &at, Some(edit)).await, 409);
    let at = format!("{theirs_at}/duplicate");
    assert_eq!(ada.status(Method::POST, &at, None).await, 409);
    let (_, rows) = srv.state.store.everything(ws).await.unwrap();
    let kept: Vec<&str> = rows
        .iter()
        .filter(|r| r.model == ModelKind::Issue)
        .map(|r| r.str("title"))
        .collect();
    assert!(kept.contains(&"Zebra title"), "{kept:?}");

    // Nobody can block, or unblock, in another's name.
    let forged = json!({"writes": [{"action": "put", "model": "user_block",
        "fields": {"user_id": ada.id, "blocked_id": ada.id, "created_at": 1}}]});
    assert!(alan.status(Method::POST, "/records", Some(forged)).await >= 400);
    let lifted = json!({"writes": [{"action": "delete", "model": "user_block",
        "fields": {"user_id": ada.id, "blocked_id": alan.id}}]});
    alan.status(Method::POST, "/records", Some(lifted)).await;
    assert_eq!(ada.get("/blocks").await.as_array().unwrap().len(), 1);

    // Unblocked, everything reads as before.
    assert_eq!(ada.status(Method::DELETE, &block_alan, None).await, 204);
    assert_eq!(ada.status(Method::DELETE, &block_alan, None).await, 204);
    assert!(ada.get(&mine_at).await.to_string().contains("Walrus"));
    assert!(ada.get("/issues").await.to_string().contains("Zebra title"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn moving_another_persons_issue_keeps_its_maker_and_text(pool: PgPool) {
    let (srv, mail) = server(pool, |_| {}).await;
    let (ada, alan, ws, team) = pair(&srv, &mail).await;
    let design = json!({"name": "Design", "key": "des"});
    let design = text(&ada.ok(Method::POST, "/teams", Some(design)).await["id"]);
    let new = |title: &str, said: &str| json!({"team_id": team, "title": title, "description": lines(said)});
    // Each of Alan's issues is moved by Ada: first as anyone would, then with Alan blocked.
    for (title, said, blocked) in [
        ("Zebra title", "Zebra words", false),
        ("Walrus title", "Walrus words", true),
    ] {
        let made = alan
            .ok(Method::POST, "/issues", Some(new(title, said)))
            .await;
        if blocked {
            let block = format!("/blocks/{}", alan.id);
            assert_eq!(ada.status(Method::PUT, &block, None).await, 204);
        }
        let at = format!("/issues/{}/move", text(&made["id"]));
        let moved = ada
            .ok(Method::POST, &at, Some(json!({"team_id": design})))
            .await;
        assert_eq!(moved["team_id"], json!(design));
        // What Ada is answered still hides what she chose not to see.
        let shown = if blocked {
            "Issue from someone you blocked"
        } else {
            title
        };
        assert_eq!(moved["title"], shown);

        let (_, rows) = srv.state.store.everything(ws).await.unwrap();
        let issues: Vec<_> = rows
            .iter()
            .filter(|r| r.model == ModelKind::Issue)
            .collect();
        assert!(!issues.iter().any(|r| json!(r.id) == made["id"]));
        let kept = issues.iter().find(|r| json!(r.id) == moved["id"]).unwrap();
        assert_eq!(kept.str("title"), title);
        assert_eq!(kept.id_field("creator_id"), Some(alan.id));
        let Some(Value::Bytes(body)) = kept.get("description") else {
            panic!("no description: {kept:?}");
        };
        assert_eq!(richtext::to_plain(body).trim(), said);
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_report_is_kept_and_mailed_to_the_operator(pool: PgPool) {
    let (srv, mail) = server(pool, |c| {
        c.support_email = Some("help@example.test".into());
    })
    .await;
    let (ada, alan, _, team) = pair(&srv, &mail).await;
    let new = json!({"team_id": team, "title": "Rude title", "description": lines("Rude words")});
    let issue = alan.ok(Method::POST, "/issues", Some(new)).await;
    let at = format!("/issues/{}/comments", text(&issue["id"]));
    let said = json!({"lines": lines("Rude remark")});
    let after = alan.ok(Method::POST, &at, Some(said)).await;
    let comment = after["comments"][0]["id"].clone();

    let report = json!({"issue_id": issue["id"], "comment_id": comment, "reason": "abuse",
        "note": "Please look"});
    let made = ada.ok(Method::POST, "/reports", Some(report.clone())).await;
    assert!(made["id"].is_string(), "{made}");
    assert_eq!(server::reports::run(&srv.state).await.unwrap(), 1);
    let sent = mail.next().await;
    assert_eq!(sent.to, "help@example.test");
    for part in [
        "Reason: abuse",
        "alan@example.test",
        "ada@example.test",
        "Rude remark",
        "Please look",
    ] {
        assert!(sent.body.contains(part), "{part}: {}", sent.body);
    }
    assert_eq!(server::reports::run(&srv.state).await.unwrap(), 0);

    // Nothing to report: one's own words, a comment that is not on the issue, no such reason.
    let own = alan.status(Method::POST, "/reports", Some(report.clone()));
    assert_eq!(own.await, 400);
    let gone = json!({"issue_id": issue["id"], "comment_id": Uuid::now_v7(), "reason": "spam"});
    assert_eq!(ada.status(Method::POST, "/reports", Some(gone)).await, 404);
    let odd = json!({"issue_id": issue["id"], "reason": "because"});
    assert!(ada.status(Method::POST, "/reports", Some(odd)).await >= 400);
    let long = json!({"issue_id": issue["id"], "reason": "spam", "note": "x".repeat(1001)});
    assert_eq!(ada.status(Method::POST, "/reports", Some(long)).await, 400);

    // Ten an hour.
    let whole = json!({"issue_id": issue["id"], "reason": "other"});
    for _ in 0..9 {
        ada.ok(Method::POST, "/reports", Some(whole.clone())).await;
    }
    let more = ada.status(Method::POST, "/reports", Some(whole));
    assert_eq!(more.await, 429);

    let terms = srv.http.get(format!("{}/terms", srv.base)).send();
    let terms = terms.await.unwrap();
    assert_eq!(terms.status(), 200);
    assert!(terms.text().await.unwrap().contains("Report and block"));
}
