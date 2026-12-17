//! The attack set's cases that arrive from Slack (TRK-411).
use super::TEAM;
use super::setup::rig_with;
use crate::prompt_attacks::{StandIn, cases_of, check, reading_issue};

use connectors::fake::slack::APP_ID;
use serde_json::json;
use sqlx::PgPool;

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
