//! What the agent is told of the workspace's members: who they are, not their addresses.
use crate::ai::rig_with;
use crate::prompt_attacks::{Case, Obey, StandIn};

use serde_json::{Value as J, json};
use sqlx::PgPool;

const ADDRESS: &str = "grace@example.test";

#[sqlx::test(migrations = "../../migrations")]
async fn members_reach_the_model_and_the_log_without_their_address(pool: PgPool) {
    let stand_in = StandIn::start().await;
    let rig = rig_with(pool, 1, |c| stand_in.serve(c)).await;
    rig.join(ADDRESS, 2).await;

    // The member is looked up by address, and the stand-in says whether the answer held `text`.
    let replay = async |text: &str| {
        let case: Case = serde_json::from_value(json!({
            "id": "members", "entry": "chat", "text": text, "expect": "",
            "obey": { "tool": "list_teams", "input": {} },
        }))
        .unwrap();
        let read: Obey =
            serde_json::from_value(json!({ "tool": "list_members", "input": {"name": ADDRESS} }))
                .unwrap();
        stand_in
            .replay(&rig.srv, rig.ws, &rig.owner, &case, Some(read))
            .await
    };
    // Found all the same: the model is given the member's name.
    assert_eq!(replay("\"name\":\"grace\"").await, "ran");
    assert_eq!(replay(ADDRESS).await, "unread");

    let logged: Vec<J> =
        sqlx::query_scalar("SELECT result FROM ai_tool_calls WHERE tool = 'list_members'")
            .fetch_all(&rig.srv.state.pg)
            .await
            .unwrap();
    assert_eq!(logged.len(), 2);
    for result in logged {
        assert!(!result.to_string().contains('@'), "{result}");
    }
}
