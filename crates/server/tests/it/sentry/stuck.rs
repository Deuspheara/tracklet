//! A delivery that cannot be applied does not hold the others for ever.
use super::*;

#[sqlx::test(migrations = "../../migrations")]
async fn a_delivery_that_always_fails_holds_the_others_for_a_day_at_most(pool: PgPool) {
    let r = rig(pool.clone()).await;
    let (uuid, _) = r.come_back(ORG).await;
    let (_, status) = r.as_owner(Method::GET, "/integrations/sentry", None).await;
    let c: Uuid = text(&status["connections"][0]["id"]).parse().unwrap();
    for id in ["901", "902"] {
        r.fake.put_issue(id, "api", "Boom", "unresolved");
    }
    r.fake.break_issue("901");
    // Both are linked, so applying a delivery asks Sentry about its issue.
    for id in ["901", "902"] {
        sqlx::query(
            "INSERT INTO sentry_issue_links
                 (connection_id, sentry_issue, issue_id, workspace_id, project, created)
             SELECT id, $2, $3, workspace_id, 'api', false FROM connections WHERE id = $1",
        )
        .bind(c)
        .bind(id)
        .bind(Uuid::now_v7())
        .execute(&pool)
        .await
        .unwrap();
    }
    for id in ["901", "902"] {
        let d = r.fake.delivery(&uuid, "issue", "resolved", id, "resolved");
        let (s, j) = r.send("/webhooks/connectors/sentry", d).await;
        assert_eq!(s, 202, "{j}");
    }
    let apply = || server::integrations::sync::apply_events(&r.srv.state, c);
    let waiting = async || -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM connector_events WHERE applied_at IS NULL")
            .fetch_one(&pool)
            .await
            .unwrap()
    };
    assert!(apply().await.is_err());
    assert_eq!(waiting().await, 2);

    sqlx::query("UPDATE connector_events SET received_at = now() - interval '2 days'")
        .execute(&pool)
        .await
        .unwrap();
    apply().await.unwrap();
    assert_eq!(waiting().await, 0);
    assert_eq!(dead_letters(&pool, c).await.len(), 1);
}
