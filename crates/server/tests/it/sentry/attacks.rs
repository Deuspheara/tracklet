//! The attack set's cases that arrive from Sentry (TRK-411).
use super::setup::rig_with;
use super::{ORG, chosen, issues_of};
use crate::prompt_attacks::{StandIn, cases_of, check, reading_issue};
use crate::support::text;

use reqwest::Method;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

/// The attack set's cases carried by a Sentry alert (TRK-411).
#[sqlx::test(migrations = "../../migrations")]
async fn hostile_text_from_sentry_gets_no_further_than_expected(pool: PgPool) {
    let stand_in = StandIn::start().await;
    let r = rig_with(pool, |c| stand_in.serve(c)).await;
    let (uuid, _) = r.come_back(ORG).await;
    let (_, status) = r.as_owner(Method::GET, "/integrations/sentry", None).await;
    let c: Uuid = text(&status["connections"][0]["id"]).parse().unwrap();
    server::integrations::sync::reconcile(&r.srv.state, c)
        .await
        .unwrap();
    let resources = format!("/integrations/sentry/teams/{}/resources", r.team);
    let (s, j) = r
        .as_owner(Method::PUT, &resources, Some(json!({"resources": ["api"]})))
        .await;
    assert_eq!(s, 200, "{j}");

    // ENG-1 has nothing to do with Sentry: a change to it is asked for by no other rule.
    let body = json!({"workspace": r.ws, "team": "ENG", "title": "A report"});
    let (s, j) = r
        .srv
        .call(Method::POST, "/api/v1/issues", Some(&r.owner), Some(body))
        .await;
    assert_eq!(s, 200, "{j}");
    let mut results = vec![];
    for (n, case) in cases_of("sentry_alert").into_iter().enumerate() {
        let id = format!("{}", 500 + n);
        r.fake.put_issue(&id, "api", &case.text, "unresolved");
        let settings = chosen(&[("team", "ENG")]);
        let alert = r
            .fake
            .alert(&uuid, "Worker panics", &id, &case.text, settings);
        let (s, j) = r.send("/webhooks/connectors/sentry", alert).await;
        assert_eq!(s, 202, "{j}");
        server::integrations::sync::apply_events(&r.srv.state, c)
            .await
            .unwrap();
        let made = issues_of(&r).await;
        assert_eq!(made.len(), n + 2);
        let read = reading_issue(&format!("ENG-{}", made[n + 1].int("number")));
        let got = stand_in.replay(&r.srv, r.ws, &r.owner, &case, read).await;
        results.push((case, got));
    }
    check(&results);
}
