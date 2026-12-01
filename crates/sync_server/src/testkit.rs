//! Fixtures shared by tests, the simulation and the seed binary.
use crate::authz::Scopes;
use crate::engine::*;
use model::*;
use protocol::*;
use uuid::Uuid;

pub fn system_ctx(ws: Uuid, user: Uuid) -> AuthCtx {
    AuthCtx {
        user_id: user,
        workspace_id: ws,
        scopes: Scopes::FULL,
        system: true,
        token: None,
    }
}
pub fn user_ctx(ws: Uuid, user: Uuid) -> AuthCtx {
    AuthCtx {
        user_id: user,
        workspace_id: ws,
        scopes: Scopes::FULL,
        system: false,
        token: None,
    }
}

pub use crate::transaction as tx;

pub fn user_ops(id: Uuid, name: &str, kind: i64, role: i64, teams: &[Uuid]) -> Vec<Op> {
    user_ops_with_email(id, name, &format!("{name}@example.com"), kind, role, teams)
}

pub fn user_ops_with_email(
    id: Uuid,
    name: &str,
    email: &str,
    kind: i64,
    role: i64,
    teams: &[Uuid],
) -> Vec<Op> {
    let mut ops = vec![
        Op::Insert {
            model: ModelKind::User,
            id,
            fields: User {
                id,
                name: name.into(),
                email: email.to_string(),
                color: "#5b6ee1".into(),
                kind,
                created_at: 0,
            }
            .to_fields(),
        },
        Op::Insert {
            model: ModelKind::Membership,
            id: Uuid::new_v5(&NS, format!("{id}/ws").as_bytes()),
            fields: Membership {
                id: Uuid::new_v5(&NS, format!("{id}/ws").as_bytes()),
                user_id: id,
                team_id: None,
                role,
            }
            .to_fields(),
        },
    ];
    for t in teams {
        let mid = Uuid::new_v5(&NS, format!("{t}/member/{id}").as_bytes());
        ops.push(Op::Insert {
            model: ModelKind::Membership,
            id: mid,
            fields: Membership {
                id: mid,
                user_id: id,
                team_id: Some(*t),
                role: ROLE_MEMBER,
            }
            .to_fields(),
        });
    }
    ops
}

pub struct World {
    pub ws: Uuid,
    pub owner: Uuid,
    pub team: Uuid,
    pub states: Vec<Uuid>,
}

/// Create a workspace with an owner and one team through the system path.
pub async fn create_world(engine: &Engine, ws: Uuid, owner: Uuid) -> World {
    let team = Uuid::new_v5(&NS, format!("{ws}/team0").as_bytes());
    let mut ops = vec![Op::Insert {
        model: ModelKind::Workspace,
        id: ws,
        fields: Workspace {
            id: ws,
            name: "Demo".into(),
            slug: "demo".into(),
            created_at: 0,
        }
        .to_fields(),
    }];
    ops.extend(user_ops(owner, "owner", USER_HUMAN, ROLE_OWNER, &[]));
    ops.extend(default_team_ops(team, "Engineering", "ENG", 0, &[owner]));
    let r = engine
        .mutate(&system_ctx(ws, owner), tx(ops))
        .await
        .expect("world");
    assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
    let states = (0..5)
        .map(|i| Uuid::new_v5(&NS, format!("{team}/state/{i}").as_bytes()))
        .collect();
    World {
        ws,
        owner,
        team,
        states,
    }
}

pub async fn add_user(engine: &Engine, w: &World, id: Uuid, name: &str, role: i64, teams: &[Uuid]) {
    let r = engine
        .mutate(
            &system_ctx(w.ws, w.owner),
            tx(user_ops(id, name, USER_HUMAN, role, teams)),
        )
        .await
        .unwrap();
    assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
}

pub fn new_issue_fields(
    team: Uuid,
    state: Uuid,
    creator: Uuid,
    title: &str,
    sort_key: &str,
) -> Fields {
    Issue {
        id: Uuid::nil(),
        team_id: team,
        number: 0,
        title: title.into(),
        description: LoroBytes::default(),
        state_id: state,
        priority: 0,
        assignee_id: None,
        delegate_agent_id: None,
        label_ids: vec![],
        estimate: None,
        due_date: None,
        parent_id: None,
        project_id: None,
        cycle_id: None,
        sort_key: sort_key.into(),
        creator_id: creator,
        created_at: 0,
        archived_at: None,
    }
    .to_fields()
}
