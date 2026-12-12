//! Routes that describe the workspace and the caller: teams, statuses, labels, members, me.
//!
//! Owns: `teams`, `statuses`, `labels`, `members`, `me`.
//! Must not: answer anything outside what the caller may read.
use super::*;

#[utoipa::path(
    get, path = "/api/v1/teams", operation_id = "listTeams", tag = "workspace",
    params(Ws),
    responses((status = 200, description = "`teams`, each with its workflow `states`.", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody))
)]
pub(crate) async fn teams(
    State(st): State<AppState>,
    a: Authed,
    Query(q): Query<Ws>,
) -> ApiResult<Json<J>> {
    let ctx = st.ctx_for(&a, resolve_ws(&a, &q)?).await?;
    let v = view(&st, &ctx).await?;
    let out: Vec<J> = v
        .of(ModelKind::Team)
        .map(|t| {
            let states: Vec<J> = v.of(ModelKind::WorkflowState).filter(|s| s.id_field("team_id") == Some(t.id)).map(|s| json!({"id": s.id, "name": s.str("name"), "kind": s.int("kind"), "position": s.str("position")})).collect();
            json!({"id": t.id, "key": t.str("key"), "name": t.str("name"), "states": states})
        })
        .collect();
    Ok(Json(json!({ "teams": out })))
}

/// The workflow statuses by name, each once however many teams have it: a name means that status
/// in every team, so a form can offer one list whatever the team.
#[utoipa::path(
    get, path = "/api/v1/statuses", operation_id = "listStatuses", tag = "workspace",
    params(Ws),
    responses((status = 200, description = "`statuses`: each name once, with its `kind` and the `teams` (keys) that have it, in the order of the first team that has it.", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody))
)]
pub(crate) async fn statuses(
    State(st): State<AppState>,
    a: Authed,
    Query(q): Query<Ws>,
) -> ApiResult<Json<J>> {
    let ctx = st.ctx_for(&a, resolve_ws(&a, &q)?).await?;
    let v = view(&st, &ctx).await?;
    let mut teams: Vec<&Row> = v.of(ModelKind::Team).collect();
    teams.sort_by_key(|t| (t.str("key").to_string(), t.id));
    let mut out: Vec<(String, J)> = vec![];
    for team in teams {
        let mut states: Vec<&Row> = v
            .of(ModelKind::WorkflowState)
            .filter(|s| s.id_field("team_id") == Some(team.id))
            .collect();
        states.sort_by_key(|s| (s.str("position").to_string(), s.id));
        for s in states {
            let name = s.str("name").to_string();
            let key = name.to_lowercase();
            match out.iter_mut().find(|(k, _)| *k == key) {
                Some((_, j)) => j["teams"]
                    .as_array_mut()
                    .expect("built as an array")
                    .push(json!(team.str("key"))),
                None => out.push((
                    key,
                    json!({"name": name, "kind": s.int("kind"), "teams": [team.str("key")]}),
                )),
            }
        }
    }
    let statuses: Vec<J> = out.into_iter().map(|(_, j)| j).collect();
    Ok(Json(json!({ "statuses": statuses })))
}

#[utoipa::path(
    get, path = "/api/v1/labels", operation_id = "listLabels", tag = "workspace",
    params(Ws),
    responses((status = 200, description = "`labels`.", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody))
)]
pub(crate) async fn labels(
    State(st): State<AppState>,
    a: Authed,
    Query(q): Query<Ws>,
) -> ApiResult<Json<J>> {
    let ctx = st.ctx_for(&a, resolve_ws(&a, &q)?).await?;
    let v = view(&st, &ctx).await?;
    let out: Vec<J> = v.of(ModelKind::Label).map(|l| json!({"id": l.id, "name": l.str("name"), "color": l.str("color"), "team_id": l.id_field("team_id")})).collect();
    Ok(Json(json!({ "labels": out })))
}

/// The workspace's members (people and agents) the caller can see: to choose an assignee.
#[utoipa::path(
    get, path = "/api/v1/members", operation_id = "listMembers", tag = "workspace",
    params(Ws),
    responses((status = 200, description = "`members`, people and agents, by name, each with an `avatar` (`character`, `face`, `color`): their chosen companion, else the default of their id (an agent is a robot).", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody))
)]
pub(crate) async fn members(
    State(st): State<AppState>,
    a: Authed,
    Query(q): Query<Ws>,
) -> ApiResult<Json<J>> {
    let ctx = st.ctx_for(&a, resolve_ws(&a, &q)?).await?;
    let v = view(&st, &ctx).await?;
    let mut out: Vec<J> = v
        .of(ModelKind::User)
        .map(|u| {
            json!({
                "id": u.id, "name": u.str("name"), "email": u.str("email"),
                "is_agent": u.int("kind") == USER_AGENT,
                "avatar": avatar_json(&v, u),
            })
        })
        .collect();
    out.sort_by(|x, y| x["name"].as_str().cmp(&y["name"].as_str()));
    Ok(Json(json!({ "members": out })))
}

/// How a person is drawn: their chosen character and face, else the defaults of their id.
fn avatar_json(v: &View, u: &Row) -> J {
    let (character, face) = match v.get(ModelKind::UserAvatar, user_avatar_id(u.id)) {
        Some(r) => (r.str("character"), r.str("face")),
        None => default_avatar(u.id, u.int("kind") == USER_AGENT),
    };
    json!({"character": character, "face": face, "color": u.str("color")})
}

/// Who the token acts as and where: what a connection shows ("Ada in Acme") and tests with.
#[utoipa::path(
    get, path = "/api/v1/me", operation_id = "whoAmI", tag = "workspace",
    responses((status = 200, description = "The `user`, the `workspaces` the token may use (one when it is kept to one), its `scopes` and `kind` (`oauth`, `personal` or `agent`).", body = Object))
)]
pub(crate) async fn me(State(st): State<AppState>, a: Authed) -> ApiResult<Json<J>> {
    let user = sqlx::query!(
        "SELECT id, name, email FROM accounts WHERE id = $1",
        a.account_id
    )
    .fetch_one(&st.pg)
    .await?;
    let workspaces = sqlx::query!(
        r#"SELECT w.workspace_id AS "id!", w.slug AS "slug!", w.name AS "name!"
           FROM workspaces_index w JOIN workspace_members m ON m.workspace_id = w.workspace_id
           WHERE m.account_id = $1 AND w.deleting_at IS NULL AND ($2::uuid IS NULL OR w.workspace_id = $2)
           ORDER BY w.name"#,
        a.account_id,
        a.workspace_lock
    )
    .fetch_all(&st.pg)
    .await?;
    let workspaces: Vec<J> = workspaces
        .iter()
        .map(|w| json!({"id": w.id, "slug": w.slug, "name": w.name}))
        .collect();
    Ok(Json(json!({
        "user": {"id": user.id, "name": user.name, "email": user.email},
        "workspaces": workspaces,
        "scopes": a.scopes.to_text().split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>(),
        "kind": a.kind,
    })))
}
