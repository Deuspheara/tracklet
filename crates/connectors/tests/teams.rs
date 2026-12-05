//! Teams' connector against the stand-in: a request's Bot Connector token is taken only when
//! signed by a key the metadata names, issued by the Bot Connector, for this bot, fresh, endorsed
//! for Teams and for the activity's address; keys are read once, and a key nobody named does
//! not have them read again at once; the bot's token is asked once and again when refused;
//! connecting reads the tenant of whoever signed in.
use connectors::fake::teams::{APP_ID, APP_SECRET, BOT_TENANT, FakeTeams};
use connectors::teams::jwt::Refusal;
use connectors::teams::{Settings, Teams};
use connectors::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const TENANT: &str = "72f988bf-86f1-41af-91ab-2d7cd011db47";
const TEAM: &str = "19:team@thread.tacv2";

fn teams(fake: &FakeTeams) -> Teams {
    Teams::new(Settings {
        login_url: fake.login_url(),
        openid_url: fake.openid_url(),
        app_id: APP_ID.into(),
        app_secret: Secret::new(APP_SECRET.to_string()),
        tenant_id: BOT_TENANT.into(),
        callback: "http://tracklet.test/api/web/integrations/teams/callback".into(),
        stand_in: true,
    })
    .unwrap()
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

fn activity(fake: &FakeTeams) -> Value {
    json!({"type": "message", "channelId": "msteams", "serviceUrl": fake.service_url()})
}

async fn check(t: &Teams, token: &str, act: &Value) -> std::result::Result<(), Refusal> {
    let v = t.verify(Some(&format!("Bearer {token}")), now()).await?;
    v.fits(act)
}

#[tokio::test]
async fn only_the_bot_connectors_tokens_for_this_bot_are_taken() {
    let fake = FakeTeams::start().await.unwrap();
    let t = teams(&fake);
    let act = activity(&fake);
    let good = fake.claims();
    assert_eq!(check(&t, &fake.sign(&good), &act).await, Ok(()));
    assert_eq!(fake.key_reads(), 1);

    let with = |k: &str, v: Value| {
        let mut c = good.clone();
        c[k] = v;
        c
    };
    // A bad signature, a wrong audience, a wrong issuer, an expired token: each refused.
    assert_eq!(
        check(&t, &fake.sign_as_stranger(&good), &act).await,
        Err(Refusal::BadSignature)
    );
    assert_eq!(
        check(&t, &fake.sign(&with("aud", json!("another-bot"))), &act).await,
        Err(Refusal::Audience)
    );
    assert_eq!(
        check(
            &t,
            &fake.sign(&with("iss", json!("https://sts.windows.net/x/"))),
            &act
        )
        .await,
        Err(Refusal::Issuer)
    );
    assert_eq!(
        check(&t, &fake.sign(&with("exp", json!(now() - 3600))), &act).await,
        Err(Refusal::Expired)
    );
    // A token for another address, or an activity from another one.
    assert_eq!(
        check(
            &t,
            &fake.sign(&with("serviceurl", json!("https://elsewhere.test/"))),
            &act
        )
        .await,
        Err(Refusal::ServiceUrl)
    );
    // No token, not a JWT, an algorithm the token chose.
    assert_eq!(t.verify(None, now()).await.unwrap_err(), Refusal::Unsigned);
    assert_eq!(check(&t, "not.a-jwt", &act).await, Err(Refusal::Malformed));
    let none = fake.sign_with_header(&json!({"alg": "none", "kid": "fake-key-1"}), &good);
    assert_eq!(check(&t, &none, &act).await, Err(Refusal::Malformed));
    let hs = fake.sign_with_header(&json!({"alg": "HS256", "kid": "fake-key-1"}), &good);
    assert_eq!(check(&t, &hs, &act).await, Err(Refusal::Malformed));
    // A key nobody named is refused, and does not have the keys read again within a minute.
    let unknown = fake.sign_with_header(&json!({"alg": "RS256", "kid": "other"}), &good);
    assert_eq!(check(&t, &unknown, &act).await, Err(Refusal::BadSignature));
    assert_eq!(check(&t, &unknown, &act).await, Err(Refusal::BadSignature));
    assert_eq!(fake.key_reads(), 1);
    // A key not endorsed for Teams.
    fake.endorse(&["skype"]);
    let fresh = teams(&fake);
    assert_eq!(
        check(&fresh, &fake.sign(&good), &act).await,
        Err(Refusal::Endorsement)
    );
}

#[tokio::test]
async fn the_bot_lists_channels_and_posts_with_its_own_token() {
    let fake = FakeTeams::start().await.unwrap();
    let t = teams(&fake);
    let su = fake.service_url();
    fake.channel(TEAM, TEAM, None, "standard");
    fake.channel(TEAM, "19:eng@thread.tacv2", Some("eng"), "standard");
    fake.channel(TEAM, "19:priv@thread.tacv2", Some("secret"), "private");
    fake.channel(TEAM, "19:ext@thread.tacv2", Some("partner"), "shared");
    let channels = t.channels(&su, TEAM).await.unwrap();
    let ids: Vec<&str> = channels.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, vec![TEAM, "19:eng@thread.tacv2"]);
    assert_eq!(channels[0].name, None);

    t.post(&su, "19:eng@thread.tacv2", &json!({"type": "message"}))
        .await
        .unwrap();
    assert_eq!(fake.posts().len(), 1);
    assert_eq!(fake.posts()[0].0, "19:eng@thread.tacv2");
    // The token is kept, and asked again only when refused.
    assert_eq!(fake.bot_tokens(), 1);
    fake.expire_bot_tokens();
    t.post(&su, "19:eng@thread.tacv2", &json!({"type": "message"}))
        .await
        .unwrap();
    assert_eq!(fake.posts().len(), 2);
    // A conversation the bot left is not found; a busy one says to wait.
    fake.fail_posts(Some(403));
    assert!(matches!(
        t.post(&su, TEAM, &json!({})).await,
        Err(ConnectorError::NotFound)
    ));
    fake.fail_posts(Some(429));
    assert!(matches!(
        t.post(&su, TEAM, &json!({})).await,
        Err(ConnectorError::RateLimited(_))
    ));
    // Never to an address that is not the Bot Connector's.
    let stranger = Teams::new(Settings {
        stand_in: false,
        login_url: "https://login.microsoftonline.com".into(),
        openid_url: "https://login.botframework.com/v1/.well-known/openidconfiguration".into(),
        ..t.settings().clone()
    })
    .unwrap();
    assert!(matches!(
        stranger.post(&su, TEAM, &json!({})).await,
        Err(ConnectorError::Invalid(_))
    ));
}

#[tokio::test]
async fn connecting_reads_the_tenant_of_whoever_signed_in() {
    let fake = FakeTeams::start().await.unwrap();
    let t = teams(&fake);
    let verifier = "v".repeat(43);
    let url = t.begin_connect("state-1", &verifier).unwrap();
    assert!(
        url.contains("/organizations/oauth2/v2.0/authorize"),
        "{url}"
    );
    assert!(url.contains("code_challenge_method=S256"), "{url}");
    let code = fake.code_for(
        TENANT,
        "11111111-2222-3333-4444-555555555555",
        "ada@contoso.com",
        &url,
    );
    let back = |code: &str, verifier: &str| ConnectReturn {
        code: code.into(),
        verifier: verifier.into(),
        ..Default::default()
    };
    let done = t.finish_connect(&back(&code, &verifier)).await.unwrap();
    assert_eq!(done.connection.provider, Provider::Teams);
    assert_eq!(done.connection.external_id, TENANT);
    assert_eq!(done.account, "contoso.com");
    assert!(done.tokens.is_none());
    // A code is taken once, and only with the flow's own verifier.
    assert!(t.finish_connect(&back(&code, &verifier)).await.is_err());
    let code = fake.code_for(
        TENANT,
        "11111111-2222-3333-4444-555555555555",
        "ada@contoso.com",
        &url,
    );
    assert!(
        t.finish_connect(&back(&code, &"w".repeat(43)))
            .await
            .is_err()
    );
    // Refused at Microsoft: nothing to check.
    let mut q = BTreeMap::new();
    q.insert("error".to_string(), "access_denied".to_string());
    assert!(matches!(t.read_return(&q), Returned::Waiting(_)));
}
