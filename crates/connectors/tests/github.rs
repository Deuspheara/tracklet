//! The GitHub App against the stand-in: sign-in that cannot be forged, reading what changed,
//! limits and revocation, and a write made once.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use connectors::fake::{FakeGitHub, Pull};
use connectors::github::GitHubApp;
use connectors::*;
use std::time::Duration;

const REPO: &str = "acme/app";

async fn app() -> (FakeGitHub, GitHubApp, ConnectionRef, u64) {
    let fake = FakeGitHub::start().await.unwrap();
    let id = fake.install("ada", "acme", &[REPO]);
    let app = GitHubApp::new(fake.settings()).unwrap();
    let c = ConnectionRef::new(Provider::Github, id.to_string());
    (fake, app, c, id)
}

fn back(code: String, id: u64) -> ConnectReturn {
    ConnectReturn {
        code,
        claimed_id: id.to_string(),
        ..Default::default()
    }
}

#[tokio::test]
async fn connecting_takes_nothing_from_the_browser_on_trust() {
    let (fake, app, c, id) = app().await;
    let other = fake.install("mallory", "mallory", &["mallory/app"]);
    let url = app.begin_connect("s1 &x", "v").unwrap();
    assert!(
        url.contains("/apps/tracklet-test/installations/new?state=s1+%26x"),
        "{url}"
    );

    let done = app
        .finish_connect(&back(fake.code_for("ada"), id))
        .await
        .unwrap();
    assert_eq!((done.account.as_str(), &done.connection), ("acme", &c));

    // Someone else's installation, an unknown code, a used code, not a number.
    let refused =
        |r: Result<Connected>| assert!(matches!(r, Err(ConnectorError::Refused(_))), "{r:?}");
    refused(app.finish_connect(&back(fake.code_for("ada"), other)).await);
    refused(app.finish_connect(&back("made-up".into(), id)).await);
    let code = fake.code_for("ada");
    app.finish_connect(&back(code.clone(), id)).await.unwrap();
    refused(app.finish_connect(&back(code, id)).await);
    let forged = ConnectReturn {
        code: fake.code_for("ada"),
        claimed_id: "1/../2".into(),
        ..Default::default()
    };
    refused(app.finish_connect(&forged).await);
    fake.suspend(id, true);
    refused(app.finish_connect(&back(fake.code_for("ada"), id)).await);
}

#[tokio::test]
async fn reads_only_what_changed() {
    let (fake, app, c, _) = app().await;
    let stream = Stream(REPO.into());
    assert_eq!(app.streams(&c).await.unwrap(), vec![stream.clone()]);

    let mut old = Pull::open(1, "old and merged", "a");
    old.merged = true;
    old.updated -= 3_000;
    let mut waiting = Pull::open(2, "still open", "b");
    waiting.updated -= 2_000;
    fake.put_pull(REPO, old);
    fake.put_pull(REPO, waiting.clone());

    // The first read is of the open ones.
    let start = Cursor::default();
    assert!(app.check(&c, &stream, &start).await.unwrap().changed);
    let first = app.changes(&c, &stream, &start).await.unwrap();
    assert_eq!(numbers(&first), [2]);
    assert!(!first.truncated);

    // Nothing new: one conditional request answers so.
    let mut at = first.next;
    at.tag = app.check(&c, &stream, &at).await.unwrap().tag;
    fake.forget_calls();
    let quiet = app.check(&c, &stream, &at).await.unwrap();
    assert!(!quiet.changed);
    assert_eq!(fake.calls(), [format!("GET /repos/{REPO}/pulls")]);

    // A merge and a new one, oldest first; the unchanged old one is not read again.
    waiting.merged = true;
    waiting.updated += 1_900;
    fake.put_pull(REPO, waiting);
    fake.put_pull(REPO, Pull::open(3, "new", "c"));
    assert!(app.check(&c, &stream, &at).await.unwrap().changed);
    let next = app.changes(&c, &stream, &at).await.unwrap();
    assert_eq!(numbers(&next), [2, 3]);
    assert_eq!(app.item(&c, &stream, 3).await.unwrap()["title"], "new");
    assert!(matches!(
        app.item(&c, &stream, 99).await,
        Err(ConnectorError::NotFound)
    ));
    assert!(app.streams(&c).await.is_ok());
    assert!(matches!(
        app.check(&c, &Stream("../x".into()), &at).await,
        Err(ConnectorError::Invalid(_))
    ));
}

fn numbers(page: &Page) -> Vec<i64> {
    page.items
        .iter()
        .filter_map(|i| i["number"].as_i64())
        .collect()
}

#[tokio::test]
async fn limits_failures_and_revocation_say_what_to_do() {
    let (fake, app, c, id) = app().await;
    app.streams(&c).await.unwrap();
    fake.limit(1, 17);
    match app.streams(&c).await {
        Err(ConnectorError::RateLimited(wait)) => assert_eq!(wait, Duration::from_secs(17)),
        other => panic!("{other:?}"),
    }
    fake.fail(1);
    assert!(matches!(
        app.streams(&c).await,
        Err(ConnectorError::Unavailable(_))
    ));
    assert!(app.streams(&c).await.is_ok());

    fake.suspend(id, true);
    assert!(matches!(
        app.streams(&c).await,
        Err(ConnectorError::Revoked)
    ));
    fake.suspend(id, false);
    assert!(app.streams(&c).await.is_ok());

    app.disconnect(&c).await.unwrap();
    assert!(!fake.installed(id));
    app.disconnect(&c).await.unwrap();
    assert!(matches!(
        app.streams(&c).await,
        Err(ConnectorError::Revoked)
    ));
}

#[tokio::test]
async fn a_comment_is_written_once_even_when_the_answer_is_lost() {
    let (fake, app, c, _) = app().await;
    let op = ProviderOp::Comment {
        repo: REPO.into(),
        number: 7,
        body: "Linked to ENG-1".into(),
    };
    let key = EffectKey("run-1/call-2".into());
    fake.drop_next_comment_answer();
    assert!(matches!(
        app.write(&c, &op, &key).await,
        Err(ConnectorError::Unavailable(_))
    ));
    let made = app.write(&c, &op, &key).await.unwrap();
    assert_eq!(app.write(&c, &op, &key).await.unwrap(), made);
    let comments = fake.comments(REPO, 7);
    assert_eq!(comments.len(), 1);
    assert!(
        comments[0].starts_with("Linked to ENG-1") && comments[0].contains("tracklet:run-1/call-2")
    );
    // Another write is another comment.
    app.write(&c, &op, &EffectKey("run-2/call-1".into()))
        .await
        .unwrap();
    assert_eq!(fake.comments(REPO, 7).len(), 2);
    assert!(
        app.write(&c, &op, &EffectKey("a --> b".into()))
            .await
            .is_err()
    );
}

/// GitHub hands out `BEGIN RSA PRIVATE KEY` files.
#[tokio::test]
async fn the_key_as_github_gives_it_is_read() {
    let fake = FakeGitHub::start().await.unwrap();
    let id = fake.install("ada", "acme", &[REPO]);
    let mut settings = fake.settings();
    let body: String = settings
        .private_key
        .lines()
        .filter(|l| !l.starts_with("-----"))
        .collect();
    // The PKCS #1 key is what a PKCS #8 file of an RSA key wraps, after 26 bytes of header.
    let inner = &STANDARD.decode(body).unwrap()[26..];
    settings.private_key = format!(
        "-----BEGIN RSA PRIVATE KEY-----\n{}\n-----END RSA PRIVATE KEY-----\n",
        STANDARD.encode(inner)
    );
    let app = GitHubApp::new(settings.clone()).unwrap();
    let c = ConnectionRef::new(Provider::Github, id.to_string());
    assert_eq!(app.streams(&c).await.unwrap().len(), 1);
    settings.private_key = "nonsense".into();
    assert!(GitHubApp::new(settings).is_err());
}

#[tokio::test]
async fn one_blocked_repository_is_skipped_and_revokes_nothing() {
    let (fake, app, c, _) = app().await;
    let stream = Stream(REPO.into());
    fake.block(REPO);
    let start = Cursor::default();
    let checked = app.check(&c, &stream, &start).await;
    assert!(
        matches!(checked, Err(ConnectorError::NotFound)),
        "{checked:?}"
    );
    let read = app.changes(&c, &stream, &start).await;
    assert!(matches!(read, Err(ConnectorError::NotFound)));
    // The installation still answers for itself.
    assert_eq!(app.streams(&c).await.unwrap(), vec![stream]);
}
