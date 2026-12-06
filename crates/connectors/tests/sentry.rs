//! Sentry's connector against the stand-in, with a vault in memory: an organisation is found in
//! its own region (US or EU) and asked there from then on, while installing, verifying and
//! removing stay on sentry.io's own address; an organisation no region knows is refused.
use async_trait::async_trait;
use connectors::fake::sentry::FakeSentry;
use connectors::sentry::Sentry;
use connectors::*;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::Arc;

const LOCAL: &str = "0190f5c2-2222-7aaa-8bbb-00000000000b";

#[derive(Default)]
struct MemoryVault {
    rows: Mutex<HashMap<String, Held>>,
}

#[async_trait]
impl TokenStore for MemoryVault {
    async fn read(&self, c: &ConnectionRef) -> Result<Held> {
        let key = c.local_id.clone().unwrap_or_default();
        self.rows
            .lock()
            .get(&key)
            .cloned()
            .ok_or(ConnectorError::Revoked)
    }

    async fn refresh(&self, c: &ConnectionRef, _stale: i64, how: &dyn Refresh) -> Result<Held> {
        let key = c.local_id.clone().unwrap_or_default();
        let old = self.read(c).await?;
        let tokens = how.refresh(&old.tokens).await?;
        let new = Held {
            tokens,
            generation: old.generation + 1,
        };
        self.rows.lock().insert(key, new.clone());
        Ok(new)
    }
}

/// Install in `org` of `region`, keep the tokens; answers the connection as the server keeps it.
async fn connect(
    fake: &FakeSentry,
    sentry: &Sentry,
    vault: &MemoryVault,
    org: &str,
    region: &str,
) -> Result<ConnectionRef> {
    let (uuid, code) = fake.install_in(org, region);
    let back = ConnectReturn {
        code,
        claimed_id: format!("{uuid}/{org}"),
        ..Default::default()
    };
    let done = sentry.finish_connect(&back).await?;
    assert_eq!(done.account, org);
    vault.rows.lock().insert(
        LOCAL.into(),
        Held {
            tokens: done.tokens.unwrap(),
            generation: 1,
        },
    );
    Ok(done.connection.local(LOCAL))
}

#[tokio::test]
async fn an_organisation_is_asked_in_its_own_region() {
    for region in ["us", "de"] {
        let fake = FakeSentry::start().await.unwrap();
        let vault = Arc::new(MemoryVault::default());
        let sentry = Sentry::new(fake.settings(), vault.clone()).unwrap();
        let c = connect(&fake, &sentry, &vault, "acme", region)
            .await
            .unwrap();
        assert_eq!(c.account.as_deref(), Some("acme"));
        fake.project("api");
        fake.put_issue("7", "api", "Boom", "unresolved");
        assert_eq!(sentry.issue(&c, "7").await.unwrap().status, "unresolved");
        sentry.set_status(&c, "7", "resolved").await.unwrap();
        assert_eq!(fake.status_of("7").as_deref(), Some("resolved"));
        let streams = sentry.streams(&c).await.unwrap();
        assert_eq!(streams, vec![Stream("api".into())]);
        // Installing and verifying went to sentry.io's own address.
        sentry.confirm(&c).await.unwrap();
        assert!(fake.verified(&c.external_id));
        // The region was found once, at sign-in, and remembered.
        let asked: Vec<String> = fake
            .calls()
            .into_iter()
            .filter(|c| c.ends_with("organization"))
            .collect();
        let expected: Vec<String> = match region {
            "us" => vec!["GET us organization".into()],
            _ => vec!["GET us organization".into(), "GET de organization".into()],
        };
        assert_eq!(asked, expected, "{region}");
    }
}

#[tokio::test]
async fn a_restarted_server_finds_the_region_again() {
    let fake = FakeSentry::start().await.unwrap();
    let vault = Arc::new(MemoryVault::default());
    let first = Sentry::new(fake.settings(), vault.clone()).unwrap();
    let c = connect(&fake, &first, &vault, "acme", "de").await.unwrap();
    fake.put_issue("9", "api", "Boom", "resolved");
    // Another server, which never saw the sign-in.
    let later = Sentry::new(fake.settings(), vault.clone()).unwrap();
    assert_eq!(later.issue(&c, "9").await.unwrap().status, "resolved");
    // A connection that names no organisation cannot be asked anything.
    let nameless = ConnectionRef::new(Provider::Sentry, c.external_id.clone()).local(LOCAL);
    assert!(matches!(
        later.issue(&nameless, "9").await,
        Err(ConnectorError::Invalid(_))
    ));
}

#[tokio::test]
async fn an_organisation_no_region_knows_is_refused() {
    let fake = FakeSentry::start().await.unwrap();
    let vault = Arc::new(MemoryVault::default());
    let sentry = Sentry::new(fake.settings(), vault.clone()).unwrap();
    // The browser names one organisation, the code was given for another.
    let (uuid, code) = fake.install_in("acme", "de");
    let back = ConnectReturn {
        code,
        claimed_id: format!("{uuid}/someone-else"),
        ..Default::default()
    };
    assert!(matches!(
        sentry.finish_connect(&back).await,
        Err(ConnectorError::Refused(_))
    ));
}

#[test]
fn sentry_io_links_use_the_organisations_own_address() {
    let settings = connectors::sentry::Settings {
        url: "https://sentry.io".into(),
        client_id: "c".into(),
        client_secret: Secret::new("s"),
        slug: "tracklet".into(),
        link_url: None,
        regions: vec![],
    };
    let sentry = Sentry::new(settings, Arc::new(MemoryVault::default())).unwrap();
    assert_eq!(
        sentry.issue_url("acme", "42").as_deref(),
        Some("https://acme.sentry.io/issues/42/")
    );
}

#[tokio::test]
async fn an_alert_is_kept_and_its_issue_told_at_sentrys_own_address() {
    let fake = FakeSentry::start().await.unwrap();
    let vault = Arc::new(MemoryVault::default());
    let sentry = Sentry::new(fake.settings(), vault.clone()).unwrap();
    let c = connect(&fake, &sentry, &vault, "acme", "de").await.unwrap();
    // An issue alert with Tracklet's action is kept to apply; a metric alert is not used.
    let (headers, body) = fake.alert(&c.external_id, "Panics", "7", "Boom", serde_json::json!([]));
    let signature = &headers
        .iter()
        .find(|(k, _)| k == "sentry-hook-signature")
        .unwrap()
        .1;
    let event = sentry
        .verify_webhook("event_alert", signature, &body)
        .unwrap();
    assert_eq!(event.action.as_deref(), Some("triggered"));
    assert_eq!(event.external_id.as_deref(), Some(c.external_id.as_str()));
    assert_eq!(sentry.meaning(&event), Meaning::Store);
    let metric = ConnectorEvent {
        kind: "metric_alert".into(),
        action: Some("critical".into()),
        external_id: Some(c.external_id.clone()),
        local_id: None,
    };
    assert_eq!(sentry.meaning(&metric), Meaning::Ignore);
    // The Tracklet issue made from it is told to Sentry, at Sentry's own address (documented).
    fake.put_issue("7", "api", "Boom", "unresolved");
    let url = "https://tracklet.example.test/app/acme/issue/ENG-3";
    sentry
        .link_external(&c, "7", url, "ENG", "3")
        .await
        .unwrap();
    let told = fake.external_issues();
    assert_eq!(
        told,
        vec![(
            c.external_id.clone(),
            "7".into(),
            url.into(),
            "ENG".into(),
            "3".into()
        )]
    );
    assert!(
        fake.calls()
            .contains(&"POST sentry external issue".to_string())
    );
    assert!(!fake.calls().contains(&"POST de external issue".to_string()));
    assert!(
        sentry
            .link_external(&c, "x7", url, "ENG", "3")
            .await
            .is_err()
    );
}

/// TRK-261: where Sentry's own address does not know the call, the organisation's region is asked.
#[tokio::test]
async fn an_issue_is_told_in_the_region_when_sentrys_own_address_does_not_know_the_call() {
    let fake = FakeSentry::start().await.unwrap();
    let vault = Arc::new(MemoryVault::default());
    let sentry = Sentry::new(fake.settings(), vault.clone()).unwrap();
    let c = connect(&fake, &sentry, &vault, "acme", "de").await.unwrap();
    fake.put_issue("7", "api", "Boom", "unresolved");
    fake.external_in_region_only(true);
    let url = "https://tracklet.example.test/app/acme/issue/ENG-3";
    sentry
        .link_external(&c, "7", url, "ENG", "3")
        .await
        .unwrap();
    assert_eq!(fake.external_issues().len(), 1);
    let calls = fake.calls();
    assert!(calls.contains(&"POST sentry external issue".to_string()));
    assert!(calls.contains(&"POST de external issue".to_string()));
    // An issue Sentry does not know stays not found, after both.
    assert!(matches!(
        sentry.link_external(&c, "99", url, "ENG", "4").await,
        Err(connectors::ConnectorError::NotFound)
    ));
}
