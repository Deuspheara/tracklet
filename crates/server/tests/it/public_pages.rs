//! The privacy page names what the server is set up to do, and nothing it is not.
use crate::support::*;
use sqlx::PgPool;

async fn page(srv: &Srv, path: &str) -> String {
    let r = srv.http.get(format!("{}{path}", srv.base)).send().await;
    r.unwrap().text().await.unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_privacy_page_says_only_what_is_switched_on(pool: PgPool) {
    let (plain, _) = server(pool.clone(), |c| {
        c.support_email = Some("help@example.test".into());
        c.link_previews = false;
    })
    .await;
    let (full, _) = server(pool, |c| {
        c.support_email = Some("help@example.test".into());
        c.link_previews = true;
        c.inbound_mail = Some(server::config::InboundMailConfig {
            domain: "in.example.test".into(),
            secret: "s".repeat(32),
            authserv: "mx.example.test".into(),
        });
        c.smtp_fallback = Some(c.smtp.clone());
        c.front_provider = Some("Edge & Co".into());
    })
    .await;
    let switched = [
        "For mail sent to the server",
        "passes through the mail provider that receives it",
        "Figma, Loom",
        "or a second one",
        "passes through Edge &amp; Co",
    ];
    let (without, with) = (
        page(&plain, "/privacy").await,
        page(&full, "/privacy").await,
    );
    for said in switched {
        assert!(!without.contains(said), "{said}: {without}");
        assert!(with.contains(said), "{said}: {with}");
    }
    for said in [
        "who approved it",
        "bounced or was reported as spam",
        "does not itself encrypt",
        "What agents and connected tools did for you",
        "can also have events sent to an address",
    ] {
        assert!(without.contains(said), "{said}: {without}");
    }
    for never in ["Slack", "Teams", "Sentry through this server", "Anthropic"] {
        assert!(!without.contains(never), "{never}: {without}");
    }
}

/// Teams cannot link a person, and only a run's messages are deleted after 90 days.
#[sqlx::test(migrations = "../../migrations")]
async fn the_page_promises_no_more_for_teams_and_agents_than_is_done(pool: PgPool) {
    let (srv, _) = server(pool, |c| {
        c.support_email = Some("help@example.test".into());
        c.model = Some(server::config::ModelConfig {
            api_key: "test-key".into(),
            api_url: "http://127.0.0.1:9".into(),
            model: "claude-opus-5-5".into(),
        });
        c.teams = Some(server::config::TeamsConfig {
            app_id: "11111111-1111-4111-8111-111111111111".into(),
            app_secret: "s".repeat(32),
            tenant_id: "22222222-2222-4222-8222-222222222222".into(),
            login_url: "http://127.0.0.1:9".into(),
            openid_url: "http://127.0.0.1:9".into(),
            stand_in: true,
        });
    })
    .await;
    let said = page(&srv, "/privacy").await;
    for true_of_it in [
        "Slack or Microsoft Teams channels",
        "its messages and its final answer, deleted after 90 days",
        "90 days after the last request made in it",
        "email addresses are removed",
    ] {
        assert!(said.contains(true_of_it), "{true_of_it}: {said}");
    }
    for never in ["link your Slack", "Notifications you choose to get"] {
        assert!(!said.contains(never), "{never}: {said}");
    }
}
