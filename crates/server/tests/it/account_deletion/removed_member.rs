//! Someone removed from a workspace no longer counts when its owner deletes their account.
use super::*;

/// Someone removed from a workspace is no longer a reason to keep it, or to need another owner.
#[sqlx::test(migrations = "../../migrations")]
async fn a_removed_member_does_not_count_as_one_who_stays(pool: PgPool) {
    let (srv, mail) = server(pool.clone(), |_| {}).await;
    let ada = phone(&srv, &mail, "ada@delete.test", "Ada's phone").await;
    let (ws, team) = workspace(&srv, &ada, "shared").await;
    let alan = phone(&srv, &mail, "alan@delete.test", "Alan's phone").await;
    join(&srv, &mail, &ada, &ws, &team, "alan@delete.test", &alan).await;
    let ws_id: Uuid = ws.parse().unwrap();
    let ada_id = account_id(&pool, "ada@delete.test").await.unwrap();
    let alan_id = account_id(&pool, "alan@delete.test").await.unwrap();
    let (_, rows) = srv.state.store.everything(ws_id).await.unwrap();
    let removals: Vec<_> = rows
        .iter()
        .filter(|r| r.model == ModelKind::Membership && r.id_field("user_id") == Some(alan_id))
        .map(|r| Op::Delete {
            model: r.model,
            id: r.id,
        })
        .collect();
    let done = srv
        .state
        .engine
        .mutate(&system_ctx(ws_id, ada_id), transaction(removals))
        .await;
    assert!(matches!(done, Ok(ServerMsg::Ack { .. })), "{done:?}");

    let (status, preview) = app(&srv, Method::GET, "/account/deletion", Some(&ada), None).await;
    assert_eq!(status, 200, "{preview}");
    assert_eq!(preview["workspaces"][0]["other_members"], 0, "{preview}");
    let code = ask_code(&srv, &mail, &ada).await;
    let (status, done) = delete(&srv, &ada, &code, &[&ws]).await;
    assert_eq!(status, 200, "{done}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_deletion_page_says_former_members_content_goes_too(pool: PgPool) {
    let (srv, _mail) = server(pool, |c| {
        c.support_email = Some("help@example.test".into());
        c.operator_name = Some("Ada".into());
    })
    .await;
    let page = srv.http.get(format!("{}/account-deletion", srv.base));
    let page = page.send().await.unwrap().text().await.unwrap();
    assert!(
        page.contains(
            "If you are the only member left in a workspace, tick it when you delete your \
             account: the whole workspace, everything in it and its files are deleted with your \
             account, including what former members added there."
        ),
        "{page}"
    );
}
