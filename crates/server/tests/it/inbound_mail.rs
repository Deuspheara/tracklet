//! Issues from email (TRK-183) end to end (real Postgres): signed mails from the provider become
//! issues and comments of members only, once, and everything else is dropped without an answer.
use crate::support::{self, Mailbox, Srv};

use model::*;
use protocol::*;
use reqwest::Method;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use sync_server::Store;
use sync_server::testkit::{new_issue_fields, system_ctx, tx, user_ctx};
use uuid::Uuid;

const DOMAIN: &str = "in.tracklet.test";
const SECRET: &str = "a secret of at least thirty-two characters";
const AUTHSERV: &str = "mx.inbound.test";

async fn serve(pool: PgPool, on: bool) -> (Srv, Mailbox) {
    support::server(pool, |c| {
        c.inbound_mail = on.then(|| server::config::InboundMailConfig {
            domain: DOMAIN.into(),
            secret: SECRET.into(),
            authserv: AUTHSERV.into(),
        });
    })
    .await
}

struct Place {
    token: String,
    ws: Uuid,
    team: Uuid,
}

/// Ada's workspace, with its team `ENG`.
async fn place(srv: &Srv, mail: &Mailbox) -> Place {
    let token = srv.sign_in(mail, "ada@acme.test").await;
    let (status, made) = srv
        .call(
            Method::POST,
            "/workspaces",
            Some(&token),
            Some(json!({ "name": "Acme", "slug": "acme", "team_name": "Engineering", "team_key": "ENG" })),
        )
        .await;
    assert_eq!(status, 200, "{made}");
    Place {
        token,
        ws: support::text(&made["id"]).parse().unwrap(),
        team: support::text(&made["team_id"]).parse().unwrap(),
    }
}

/// A raw mail; `vouched` adds the receiving server's verdict for the sender's domain.
fn raw(from: &str, subject: &str, body: &str, vouched: bool, extra: &str, id: &str) -> Vec<u8> {
    let domain = from.rsplit_once('@').unwrap().1;
    let results = if vouched {
        format!(
            "Authentication-Results: {AUTHSERV}; spf=pass; dkim=pass header.d={domain}; dmarc=pass header.from={domain}\r\n"
        )
    } else {
        String::new()
    };
    format!("{results}{extra}From: Someone <{from}>\r\nTo: x@{DOMAIN}\r\nSubject: {subject}\r\nMessage-ID: <{id}@{domain}>\r\n\r\n{body}\r\n")
        .into_bytes()
}

/// Hand `raw` to the server as the provider does; the status and the outcome.
async fn deliver(srv: &Srv, to: &str, raw: Vec<u8>, secret: &str) -> (u16, String) {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        .to_string();
    let r = srv
        .http
        .post(format!("{}/webhooks/inbound-mail", srv.base))
        .header("x-tracklet-timestamp", &ts)
        .header("x-tracklet-recipient", to)
        .header(
            "x-tracklet-signature",
            server::inbound::signature(secret, &ts, to, &raw),
        )
        .header("content-type", "message/rfc822")
        .body(raw)
        .send()
        .await
        .unwrap();
    let status = r.status().as_u16();
    let body: J = r.json().await.unwrap_or(J::Null);
    (
        status,
        body["outcome"].as_str().unwrap_or_default().to_string(),
    )
}

async fn address(srv: &Srv, p: &Place, method: Method) -> J {
    let (status, body) = srv
        .call(
            method,
            &format!("/workspaces/{}/teams/{}/inbound-address", p.ws, p.team),
            Some(&p.token),
            None,
        )
        .await;
    assert_eq!(status, 200, "{body}");
    body
}

async fn rows(srv: &Srv, ws: Uuid, kind: ModelKind) -> Vec<Row> {
    let all = srv
        .state
        .store
        .begin(ws)
        .await
        .unwrap()
        .all()
        .await
        .unwrap();
    all.into_iter().filter(|r| r.model == kind).collect()
}

fn markdown(r: &Row, field: &str) -> String {
    match r.get(field) {
        Some(Value::Bytes(b)) => markdown::markdown_of(b),
        _ => String::new(),
    }
}

async fn account(pool: &PgPool, email: &str) -> Uuid {
    sqlx::query_scalar("SELECT id FROM accounts WHERE email = $1")
        .bind(email)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_members_mail_becomes_an_issue_and_nothing_else_does(pool: PgPool) {
    let (srv, mail) = serve(pool.clone(), true).await;
    let p = place(&srv, &mail).await;
    let shown = address(&srv, &p, Method::POST).await;
    let to = support::text(&shown["address"]);
    assert!(
        to.starts_with("eng-") && to.ends_with(&format!("@{DOMAIN}")),
        "{to}"
    );

    let ada = raw(
        "ada@acme.test",
        "Printer on fire",
        "It smokes.\nPlease help.",
        true,
        "",
        "m1",
    );
    assert_eq!(
        deliver(&srv, &to, ada.clone(), SECRET).await,
        (200, "created".into())
    );
    let issues = rows(&srv, p.ws, ModelKind::Issue).await;
    let issue = issues
        .iter()
        .find(|i| i.str("title") == "Printer on fire")
        .expect("the issue");
    assert_eq!(
        issue.id_field("creator_id"),
        Some(account(&pool, "ada@acme.test").await)
    );
    assert_eq!(issue.id_field("team_id"), Some(p.team));
    let description = markdown(issue, "description");
    assert!(
        description.contains("It smokes.") && description.contains("Sent by email"),
        "{description}"
    );
    assert_eq!(
        deliver(&srv, &to, ada, SECRET).await,
        (200, "duplicate".into()),
        "once per Message-ID"
    );

    for (mail, outcome) in [
        (
            raw("ada@acme.test", "Unvouched", "x", false, "", "m2"),
            "not_authenticated",
        ),
        (
            raw(
                "ada@acme.test",
                "Forged",
                "x",
                false,
                "Authentication-Results: evil.test; dmarc=pass header.from=acme.test\r\n",
                "m3",
            ),
            "not_authenticated",
        ),
        (
            raw("eve@else.test", "Stranger", "x", true, "", "m4"),
            "not_a_member",
        ),
        (
            raw(
                "ada@acme.test",
                "Away",
                "x",
                true,
                "Auto-Submitted: auto-replied\r\n",
                "m5",
            ),
            "automatic",
        ),
        (
            raw(&format!("loop@{DOMAIN}"), "Loop", "x", true, "", "m6"),
            "from_this_server",
        ),
    ] {
        assert_eq!(
            deliver(&srv, &to, mail, SECRET).await,
            (200, outcome.into())
        );
    }
    let unknown = format!("eng-nothere@{DOMAIN}");
    let m = raw("ada@acme.test", "Nowhere", "x", true, "", "m7");
    assert_eq!(
        deliver(&srv, &unknown, m, SECRET).await,
        (200, "unknown_address".into())
    );
    let m = raw("ada@acme.test", "Bad signature", "x", true, "", "m8");
    assert_eq!(deliver(&srv, &to, m, "not the secret").await.0, 401);

    let titles: Vec<String> = rows(&srv, p.ws, ModelKind::Issue)
        .await
        .iter()
        .map(|i| i.str("title").to_string())
        .collect();
    assert_eq!(
        titles.iter().filter(|t| *t != "Printer on fire").count(),
        issues.len() - 1,
        "{titles:?}"
    );
    let shown = address(&srv, &p, Method::GET).await;
    // The mail to an unknown address belongs to no team.
    assert_eq!(shown["refused_last_30_days"], 5, "{shown}");

    // A new address: the old one stops working.
    let renewed = support::text(&address(&srv, &p, Method::POST).await["address"]);
    assert_ne!(renewed, to);
    let m = raw("ada@acme.test", "Old address", "x", true, "", "m9");
    assert_eq!(
        deliver(&srv, &to, m, SECRET).await,
        (200, "unknown_address".into())
    );
    assert_eq!(address(&srv, &p, Method::DELETE).await["address"], J::Null);

    // Only the workspace's admins see or change it.
    let eve = srv.sign_in(&mail, "eve@else.test").await;
    let path = format!("/workspaces/{}/teams/{}/inbound-address", p.ws, p.team);
    assert_eq!(srv.call(Method::POST, &path, Some(&eve), None).await.0, 403);
}

#[sqlx::test(migrations = "../../migrations")]
async fn one_mail_to_two_teams_makes_an_issue_in_each(pool: PgPool) {
    let (srv, mail) = serve(pool, true).await;
    let eng = place(&srv, &mail).await;
    let made = srv
        .http
        .post(format!("{}/api/web/workspaces/{}/teams", srv.base, eng.ws))
        .header("cookie", format!("tl_session={}", eng.token))
        .header("x-tracklet-web", "1")
        .json(&json!({ "name": "Ops", "key": "OPS" }))
        .send()
        .await
        .unwrap();
    assert_eq!(made.status(), 200);
    let (_, teams) = srv
        .call(
            Method::GET,
            &format!("/api/v1/teams?workspace={}", eng.ws),
            Some(&eng.token),
            None,
        )
        .await;
    let ops = Place {
        token: eng.token.clone(),
        ws: eng.ws,
        team: teams["teams"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["key"] == "OPS")
            .map(|t| support::text(&t["id"]).parse().unwrap())
            .expect("the Ops team"),
    };
    let to_eng = support::text(&address(&srv, &eng, Method::POST).await["address"]);
    let to_ops = support::text(&address(&srv, &ops, Method::POST).await["address"]);

    // An unvouched copy reusing the real mail's Message-ID arrives first: it blocks nothing.
    let forged = raw("ada@acme.test", "Both teams", "x", false, "", "two");
    assert_eq!(
        deliver(&srv, &to_eng, forged, SECRET).await,
        (200, "not_authenticated".into())
    );
    // The real mail, sent To one team and Cc the other: one issue in each, once.
    let real = raw(
        "ada@acme.test",
        "Both teams",
        "Please look.",
        true,
        "",
        "two",
    );
    for to in [&to_eng, &to_ops] {
        assert_eq!(
            deliver(&srv, to, real.clone(), SECRET).await,
            (200, "created".into()),
            "{to}"
        );
        assert_eq!(
            deliver(&srv, to, real.clone(), SECRET).await,
            (200, "duplicate".into()),
            "{to}"
        );
    }
    let mut teams: Vec<Uuid> = rows(&srv, eng.ws, ModelKind::Issue)
        .await
        .iter()
        .filter(|i| i.str("title") == "Both teams")
        .filter_map(|i| i.id_field("team_id"))
        .collect();
    teams.sort();
    let mut want = vec![eng.team, ops.team];
    want.sort();
    assert_eq!(teams, want);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_reply_comments_as_the_person_the_mail_went_to_only(pool: PgPool) {
    let (srv, mail) = serve(pool.clone(), true).await;
    let p = place(&srv, &mail).await;
    let (status, made) = srv
        .call(
            Method::POST,
            "/api/v1/issues",
            Some(&p.token),
            Some(json!({ "workspace": p.ws, "team": "ENG", "title": "Rotate the keys" })),
        )
        .await;
    assert_eq!(status, 200, "{made}");
    let issue: Uuid = support::text(&made["id"]).parse().unwrap();
    let ada = account(&pool, "ada@acme.test").await;
    let to = server::inbound::reply_address(&srv.state, p.ws, issue, ada)
        .await
        .unwrap()
        .unwrap();
    assert!(
        to.starts_with("reply+") && to.ends_with(&format!("@{DOMAIN}")),
        "{to}"
    );
    // A new address for each mail; the database keeps only hashes of them.
    let later = server::inbound::reply_address(&srv.state, p.ws, issue, ada)
        .await
        .unwrap()
        .unwrap();
    assert_ne!(later, to);
    let token = to
        .strip_prefix("reply+")
        .unwrap()
        .split('@')
        .next()
        .unwrap();
    let kept: Vec<Vec<u8>> = sqlx::query_scalar("SELECT token_hash FROM inbound_reply_tokens")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(kept.len(), 2);
    assert!(kept.iter().all(|h| h.len() == 32 && h != token.as_bytes()));

    let quoted = "Done, rotated.\n\nOn Sat, 5 Dec 2026, Tracklet <no-reply@acme.test> wrote:\n> ENG-1 Rotate the keys";
    let m = raw("ada@acme.test", "Re: ENG-1", quoted, true, "", "r1");
    assert_eq!(
        deliver(&srv, &to, m, SECRET).await,
        (200, "commented".into())
    );
    let comments = rows(&srv, p.ws, ModelKind::Comment).await;
    assert_eq!(comments.len(), 1);
    assert_eq!(markdown(&comments[0], "body").trim(), "Done, rotated.");
    assert_eq!(comments[0].id_field("author_id"), Some(ada));
    assert_eq!(comments[0].id_field("issue_id"), Some(issue));

    let m = raw("eve@else.test", "Re: ENG-1", "Me too", true, "", "r2");
    assert_eq!(
        deliver(&srv, &to, m, SECRET).await,
        (200, "not_a_member".into())
    );
    let m = raw(
        "ada@acme.test",
        "Re: ENG-1",
        "> only the quote",
        true,
        "",
        "r3",
    );
    assert_eq!(deliver(&srv, &to, m, SECRET).await, (200, "empty".into()));
    let m = raw("ada@acme.test", "Re: ENG-1", "Unvouched", false, "", "r4");
    assert_eq!(
        deliver(&srv, &to, m, SECRET).await,
        (200, "not_authenticated".into())
    );
    assert_eq!(rows(&srv, p.ws, ModelKind::Comment).await.len(), 1);
    // The address of the later mail works too.
    let m = raw(
        "ada@acme.test",
        "Re: ENG-1",
        "And the other one.",
        true,
        "",
        "r5",
    );
    assert_eq!(
        deliver(&srv, &later, m, SECRET).await,
        (200, "commented".into())
    );
    assert_eq!(rows(&srv, p.ws, ModelKind::Comment).await.len(), 2);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_notification_about_one_issue_can_be_answered(pool: PgPool) {
    let (srv, mail) = serve(pool, true).await;
    let p = place(&srv, &mail).await;
    let st = srv.state.clone();
    let all = st.store.begin(p.ws).await.unwrap().all().await.unwrap();
    let owner = all.iter().find(|r| r.model == ModelKind::User).unwrap().id;
    let state = all
        .iter()
        .find(|r| r.model == ModelKind::WorkflowState)
        .unwrap()
        .id;
    let system = system_ctx(p.ws, owner);
    let apply = async |ctx: &sync_server::AuthCtx, ops: Vec<Op>| {
        let r = st.engine.mutate(ctx, tx(ops)).await.unwrap();
        assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
    };
    let bot = Uuid::now_v7();
    apply(
        &system,
        sync_server::testkit::user_ops(bot, "Bot", USER_AGENT, ROLE_MEMBER, &[p.team]),
    )
    .await;
    let prefs = EmailPrefs {
        id: email_prefs_id(owner),
        user_id: owner,
        queue_id: p.ws,
        enabled: true,
        digest: false,
        kinds: EMAIL_KINDS_DEFAULT,
    };
    apply(
        &system,
        vec![Op::Insert {
            model: ModelKind::EmailPrefs,
            id: prefs.id,
            fields: prefs.to_fields(),
        }],
    )
    .await;
    let now = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
    };
    server::notify_mail::run(&st, p.ws, now()).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    let id = Uuid::now_v7();
    let mut fields = new_issue_fields(p.team, state, bot, "Rotate the keys", "a1");
    fields.insert("id".into(), Value::Id(id));
    fields.insert("assignee_id".into(), Value::Id(owner));
    apply(
        &user_ctx(p.ws, bot),
        vec![Op::Insert {
            model: ModelKind::Issue,
            id,
            fields,
        }],
    )
    .await;
    assert_eq!(
        server::notify_mail::run(&st, p.ws, now() + 120_000)
            .await
            .unwrap(),
        1
    );
    let sent = mail.next().await;
    let reply_to = sent
        .headers
        .iter()
        .find(|h| h.to_ascii_lowercase().starts_with("reply-to:"))
        .unwrap_or_else(|| panic!("no Reply-To in {:?}", sent.headers));
    assert!(
        reply_to.contains("reply+") && reply_to.contains(DOMAIN),
        "{reply_to}"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn issues_from_email_are_off_unless_set_up(pool: PgPool) {
    let (srv, mail) = serve(pool, false).await;
    let p = place(&srv, &mail).await;
    let m = raw("ada@acme.test", "Hello", "x", true, "", "o1");
    assert_eq!(
        deliver(&srv, &format!("eng@{DOMAIN}"), m, SECRET).await.0,
        404
    );
    let shown = address(&srv, &p, Method::GET).await;
    assert_eq!(shown["enabled"], false);
    let path = format!("/workspaces/{}/teams/{}/inbound-address", p.ws, p.team);
    assert_eq!(
        srv.call(Method::POST, &path, Some(&p.token), None).await.0,
        404
    );
    assert_eq!(
        server::inbound::reply_address(&srv.state, p.ws, Uuid::now_v7(), Uuid::now_v7())
            .await
            .unwrap(),
        None
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_mail_cut_off_before_it_made_anything_is_taken_again(pool: PgPool) {
    let (srv, mail) = serve(pool.clone(), true).await;
    let p = place(&srv, &mail).await;
    let to = support::text(&address(&srv, &p, Method::POST).await["address"]);
    let sent = raw("ada@acme.test", "Once more", "x", true, "", "cut");
    let again = async || deliver(&srv, &to, sent.clone(), SECRET).await;
    assert_eq!(again().await, (200, "created".into()));

    // As a restart in the middle leaves it: received, and nothing said of what became of it.
    let left = "UPDATE inbound_mails SET outcome = 'received'";
    sqlx::query(left).execute(&pool).await.unwrap();
    assert_eq!(
        again().await,
        (200, "duplicate".into()),
        "may still be running"
    );
    sqlx::query("UPDATE inbound_mails SET received_at = now() - interval '6 minutes'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(again().await, (200, "created".into()));
    assert_eq!(again().await, (200, "duplicate".into()));
}
