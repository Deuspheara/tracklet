//! GitLab's connector against the stand-in, with a vault in memory: sign-in with PKCE, reading,
//! refreshing once for many, a withdrawn grant, hooks kept to one per project, signed deliveries,
//! and disconnecting.
use async_trait::async_trait;
use connectors::fake::gitlab::{FakeGitLab, MergeRequest};
use connectors::gitlab::GitLab;
use connectors::*;
use parking_lot::Mutex;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

const LOCAL: &str = "0190f5c2-1111-7aaa-8bbb-00000000000a";
const VERIFIER: &str = "a-verifier-of-at-least-forty-three-characters-long";
const HOOKS: &str = "https://tracklet.example/webhooks/connectors/gitlab";

#[derive(Default)]
struct MemoryVault {
    rows: Mutex<HashMap<String, Held>>,
    refreshes: AtomicUsize,
    /// Held while refreshing, as the server's vault holds the row.
    gate: tokio::sync::Mutex<()>,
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

    async fn refresh(&self, c: &ConnectionRef, stale: i64, how: &dyn Refresh) -> Result<Held> {
        let key = c.local_id.clone().unwrap_or_default();
        let _held_row = self.gate.lock().await;
        let held = self
            .rows
            .lock()
            .get(&key)
            .cloned()
            .ok_or(ConnectorError::Revoked)?;
        if held.generation != stale {
            return Ok(held);
        }
        self.refreshes.fetch_add(1, Ordering::SeqCst);
        match how.refresh(&held.tokens).await {
            Ok(tokens) => {
                let new = Held {
                    tokens,
                    generation: stale + 1,
                };
                self.rows.lock().insert(key, new.clone());
                Ok(new)
            }
            Err(ConnectorError::Revoked) => {
                self.rows.lock().remove(&key);
                Err(ConnectorError::Revoked)
            }
            Err(e) => Err(e),
        }
    }
}

struct Setup {
    fake: FakeGitLab,
    gitlab: GitLab,
    vault: Arc<MemoryVault>,
    c: ConnectionRef,
    user: u64,
    project: u64,
}

async fn connected() -> Setup {
    let fake = FakeGitLab::start().await.unwrap();
    let user = fake.user("ada");
    let project = fake.project("acme/app", &[user]);
    fake.project("other/secret", &[]);
    let vault = Arc::new(MemoryVault::default());
    let settings = fake.settings("https://tracklet.example/cb", HOOKS, "server-key");
    let gitlab = GitLab::new(settings, vault.clone()).unwrap();
    let url = gitlab.begin_connect("state-1", VERIFIER).unwrap();
    assert!(
        url.contains("code_challenge_method=S256") && url.contains("state=state-1"),
        "{url}"
    );
    let query: BTreeMap<String, String> = [("code".to_string(), fake.code_for(user, &url))].into();
    let Returned::Back(mut back) = gitlab.read_return(&query) else {
        panic!("not back")
    };
    back.verifier = VERIFIER.into();
    let done = gitlab.finish_connect(&back).await.unwrap();
    let host = fake.url.trim_start_matches("http://").to_string();
    assert_eq!(done.connection.external_id, format!("{host}:{user}"));
    assert_eq!(done.account, "ada");
    let tokens = done.tokens.expect("tokens");
    vault.rows.lock().insert(
        LOCAL.into(),
        Held {
            tokens,
            generation: 1,
        },
    );
    let c = done.connection.local(LOCAL);
    Setup {
        fake,
        gitlab,
        vault,
        c,
        user,
        project,
    }
}

#[tokio::test]
async fn signing_in_needs_the_flows_own_verifier() {
    let s = connected().await;
    let url = s.gitlab.begin_connect("state-2", VERIFIER).unwrap();
    let back = ConnectReturn {
        code: s.fake.code_for(s.user, &url),
        claimed_id: String::new(),
        verifier: "another-verifier-of-at-least-forty-three-characters".into(),
    };
    assert!(matches!(
        s.gitlab.finish_connect(&back).await,
        Err(ConnectorError::Refused(_))
    ));
    let declined: BTreeMap<String, String> =
        [("error".to_string(), "access_denied".to_string())].into();
    assert!(matches!(
        s.gitlab.read_return(&declined),
        Returned::Waiting(_)
    ));
}

#[tokio::test]
async fn reading_lists_maintained_projects_and_changed_merge_requests() {
    let s = connected().await;
    let streams = s.gitlab.streams(&s.c).await.unwrap();
    assert_eq!(streams, vec![Stream("acme/app".into())]);
    let mut mr = MergeRequest::open(3, "ENG-1 fix", "eng-1-fix");
    s.fake.put_mr(s.project, mr.clone());
    let at = Cursor::default();
    assert!(
        s.gitlab
            .check(&s.c, &streams[0], &at)
            .await
            .unwrap()
            .changed
    );
    let page = s.gitlab.changes(&s.c, &streams[0], &at).await.unwrap();
    assert_eq!(page.items.len(), 1);
    assert_eq!(page.items[0]["iid"], 3);
    // Nothing newer than what was read.
    assert!(
        !s.gitlab
            .check(&s.c, &streams[0], &page.next)
            .await
            .unwrap()
            .changed
    );
    mr.updated += 10;
    mr.state = "merged";
    s.fake.put_mr(s.project, mr);
    assert!(
        s.gitlab
            .check(&s.c, &streams[0], &page.next)
            .await
            .unwrap()
            .changed
    );
    let item = s.gitlab.item(&s.c, &streams[0], 3).await.unwrap();
    assert_eq!(item["state"], "merged");
    // A project the person no longer maintains is skipped, not the connection.
    s.fake.leave(s.project, s.user);
    assert!(matches!(
        s.gitlab.item(&s.c, &streams[0], 3).await,
        Err(ConnectorError::NotFound)
    ));
}

#[tokio::test]
async fn tokens_refresh_once_for_many_and_a_withdrawn_grant_ends_the_connection() {
    let s = connected().await;
    s.fake.expire_tokens();
    let (a, b) = tokio::join!(s.gitlab.streams(&s.c), s.gitlab.streams(&s.c));
    assert!(a.is_ok() && b.is_ok(), "{a:?} {b:?}");
    assert_eq!(s.vault.refreshes.load(Ordering::SeqCst), 1);
    // Tokens about to end are refreshed before use.
    s.fake.token_life(60);
    s.fake.expire_tokens();
    s.gitlab.streams(&s.c).await.unwrap();
    s.gitlab.streams(&s.c).await.unwrap();
    assert!(s.vault.refreshes.load(Ordering::SeqCst) >= 3);
    s.fake.revoke_grants(s.user);
    assert!(matches!(
        s.gitlab.streams(&s.c).await,
        Err(ConnectorError::Revoked)
    ));
    assert!(
        s.vault.rows.lock().is_empty(),
        "a refused grant erases the tokens"
    );
}

#[tokio::test]
async fn one_signed_hook_per_project_and_connection() {
    let s = connected().await;
    let streams = s.gitlab.streams(&s.c).await.unwrap();
    s.gitlab.watch(&s.c, &streams).await.unwrap();
    s.gitlab.watch(&s.c, &streams).await.unwrap();
    let hooks = s.fake.hooks(s.project);
    assert_eq!(hooks, vec![(format!("{HOOKS}?c={LOCAL}"), false)]);
    s.fake.disable_hooks(s.project);
    s.gitlab.watch(&s.c, &streams).await.unwrap();
    assert_eq!(
        s.fake.hooks(s.project),
        vec![(format!("{HOOKS}?c={LOCAL}"), false)]
    );

    s.fake
        .put_mr(s.project, MergeRequest::open(4, "ENG-2", "eng-2"));
    let deliveries = s.fake.mr_deliveries(s.project, 4, "open");
    assert_eq!(deliveries.len(), 1);
    let d = &deliveries[0];
    let header = |name: &str| {
        d.headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
    };
    let event = s.gitlab.verify_delivery(&header, &d.body).unwrap();
    assert_eq!(event.local_id.as_deref(), Some(LOCAL));
    assert_eq!(s.gitlab.meaning(&event), Meaning::Store);
    let unsigned = |name: &str| header(name).filter(|_| name != "webhook-signature");
    assert!(s.gitlab.verify_delivery(&unsigned, &d.body).is_err());

    // Another workspace's connection watching the same project keeps its own hook.
    const OTHER: &str = "0190f5c2-1111-7aaa-8bbb-00000000000b";
    let held = s.vault.rows.lock()[LOCAL].clone();
    s.vault.rows.lock().insert(OTHER.into(), held);
    let other = s.c.clone().local(OTHER);
    s.gitlab.watch(&other, &streams).await.unwrap();
    s.gitlab.watch(&s.c, &streams).await.unwrap();
    assert_eq!(s.fake.hooks(s.project).len(), 2);

    s.gitlab.disconnect(&s.c).await.unwrap();
    assert_eq!(
        s.fake.hooks(s.project),
        vec![(format!("{HOOKS}?c={OTHER}"), false)]
    );
    assert!(
        s.vault.rows.lock().contains_key(OTHER) && !s.fake.granted(s.user),
        "the tokens were revoked"
    );
}

/// GitLab with no application: only a read-only personal access token connects.
fn token_only(fake: &FakeGitLab, vault: Arc<MemoryVault>) -> GitLab {
    let mut settings = fake.settings("https://tracklet.example/cb", HOOKS, "server-key");
    settings.client_id = String::new();
    settings.client_secret = Secret::new("");
    GitLab::new(settings, vault).unwrap()
}

#[tokio::test]
async fn a_read_only_token_connects_reads_and_writes_nothing() {
    let fake = FakeGitLab::start().await.unwrap();
    let user = fake.user("ada");
    let reported = fake.project("corp/firmware", &[]);
    fake.reporter(reported, user);
    fake.project("corp/secret", &[]);
    let vault = Arc::new(MemoryVault::default());
    let gitlab = token_only(&fake, vault.clone());
    let registered = connectors::gitlab::registered(token_only(&fake, vault.clone()));
    assert!(registered.configured() && registered.token.is_some());
    assert!(
        registered.connect.is_none() && registered.webhook.is_none(),
        "no OAuth or hooks without an application"
    );

    let token = fake.personal_token(user, &["read_api"], Some("2099-03-04"));
    let done = gitlab
        .connect_with_token(&format!(" {token}\n"))
        .await
        .unwrap();
    let host = fake.url.trim_start_matches("http://").to_string();
    assert_eq!(done.connection.external_id, format!("{host}:{user}"));
    assert_eq!(done.account, "ada");
    let tokens = done.tokens.expect("the token, for the vault");
    assert_eq!(tokens.access.expose(), token);
    assert!(tokens.refresh.is_none());
    assert_eq!(
        tokens.expires_at_ms,
        Some(4_076_352_000_000),
        "end of 2099-03-04 UTC"
    );
    vault.rows.lock().insert(
        LOCAL.into(),
        Held {
            tokens,
            generation: 1,
        },
    );
    let c = done.connection.local(LOCAL);

    // A Reporter's projects are read; hooks are not added.
    let streams = gitlab.streams(&c).await.unwrap();
    assert_eq!(streams, vec![Stream("corp/firmware".into())]);
    fake.put_mr(reported, MergeRequest::open(12, "ENG-1 fix", "eng-1-fix"));
    let page = gitlab
        .changes(&c, &streams[0], &Cursor::default())
        .await
        .unwrap();
    assert_eq!(page.items.len(), 1);
    assert_eq!(gitlab.item(&c, &streams[0], 12).await.unwrap()["iid"], 12);
    gitlab.watch(&c, &streams).await.unwrap();
    assert!(fake.hooks(reported).is_empty());
    gitlab.disconnect(&c).await.unwrap();
    assert_eq!(
        fake.writes(),
        Vec::<String>::new(),
        "nothing written at GitLab"
    );
    assert_eq!(vault.refreshes.load(Ordering::SeqCst), 0);

    // Revoked at GitLab: the connection ends at once, with nothing to refresh.
    fake.revoke_personal(&token);
    assert!(matches!(
        gitlab.streams(&c).await,
        Err(ConnectorError::Revoked)
    ));
    assert_eq!(vault.refreshes.load(Ordering::SeqCst), 0);
    assert_eq!(fake.writes(), Vec::<String>::new());
}

#[tokio::test]
async fn only_a_working_read_only_personal_token_connects() {
    let fake = FakeGitLab::start().await.unwrap();
    let user = fake.user("ada");
    let gitlab = token_only(&fake, Arc::new(MemoryVault::default()));
    let refused = async |token: &str| match gitlab.connect_with_token(token).await {
        Err(ConnectorError::Refused(why)) => why,
        other => panic!("{token}: {:?}", other.map(|c| c.account)),
    };
    let writer = fake.personal_token(user, &["api"], Some("2099-01-01"));
    assert!(refused(&writer).await.contains("more than read (api)"));
    let mixed = fake.personal_token(user, &["read_api", "write_repository"], None);
    assert!(refused(&mixed).await.contains("write_repository"));
    let narrow = fake.personal_token(user, &["read_user"], None);
    assert!(refused(&narrow).await.contains("read_api"));
    let old = fake.personal_token(user, &["read_api"], Some("2001-01-01"));
    assert!(refused(&old).await.contains("expired"));
    let gone = fake.personal_token(user, &["read_api"], None);
    fake.revoke_personal(&gone);
    assert!(refused(&gone).await.contains("did not accept"));
    assert!(refused("glpat-unknown").await.contains("did not accept"));
    assert!(refused("").await.contains("not a GitLab access token"));
    assert!(
        refused("two words")
            .await
            .contains("not a GitLab access token")
    );
    // An OAuth token is not a personal one.
    let s = connected().await;
    let oauth = s.vault.rows.lock()[LOCAL]
        .tokens
        .access
        .expose()
        .to_string();
    let other = GitLab::new(
        s.fake.settings("https://tracklet.example/cb", HOOKS, "k"),
        Arc::new(MemoryVault::default()),
    )
    .unwrap();
    assert!(matches!(
        other.connect_with_token(&oauth).await,
        Err(ConnectorError::Refused(_))
    ));
    assert_eq!(fake.writes(), Vec::<String>::new());
}
