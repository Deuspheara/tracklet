//! A run started by an event is given no tool that removes (TRK-415).
use super::*;

/// A run nobody is in front of removes nothing: it is not offered the tools for it, and a
/// model that names one all the same is refused. So is what goes on in its chat.
#[sqlx::test(migrations = "../../migrations")]
async fn a_run_started_by_an_event_removes_nothing(pool: PgPool) {
    let stand_in = StandIn::start().await;
    let (rig, _) = stage(pool, |c| stand_in.serve(c)).await;
    const REMOVING: [&str; 3] = ["archive_issue", "delete_issue", "archive_document"];
    let body = json!({"workspace": rig.ws, "team": "ENG", "title": "Page", "content": ""});
    made(&rig, "/api/v1/documents", body).await;
    let offers = |name: &str| {
        stand_in
            .script
            .lock()
            .unwrap()
            .offered
            .iter()
            .any(|o| o == name)
    };
    let asks_for = async |tool: &str, by_event: bool, chat: Option<Uuid>| {
        let input = match tool {
            "archive_document" => json!({ "document": "Page" }),
            _ => json!({ "issue": "ENG-1" }),
        };
        *stand_in.script.lock().unwrap() = Script {
            obey: read(tool, input),
            ..Script::default()
        };
        let body = json!({ "prompt": "Tidy up.", "chat": chat });
        let id = asked(&rig.srv, rig.ws, &rig.owner, body).await;
        if by_event {
            sqlx::query("UPDATE ai_runs SET by_event = true WHERE id = $1")
                .bind(id)
                .execute(&rig.srv.state.pg)
                .await
                .unwrap();
        }
        go(&rig.srv, id).await;
        let became = outcome(&rig.srv, id, tool).await.unwrap();
        (id, became)
    };
    for tool in REMOVING {
        let (id, became) = asks_for(tool, false, None).await;
        assert_eq!(became, "asked", "{tool}");
        assert!(offers(tool));
        clear(&rig.srv, id).await;

        let (first, became) = asks_for(tool, true, None).await;
        assert!(became.starts_with("refused"), "{tool}: {became}");
        assert!(!offers(tool), "{tool}");
        // The other tools stay.
        assert!(offers("get_issue") && offers("comment"));
        clear(&rig.srv, first).await;

        let (next, became) = asks_for(tool, false, Some(first)).await;
        assert!(
            became.starts_with("refused"),
            "{tool}, gone on with: {became}"
        );
        clear(&rig.srv, next).await;
    }
}
