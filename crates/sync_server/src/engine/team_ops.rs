//! The operations that make a new team.
//!
//! Owns: `default_team_ops`.
//! Must not: write: callers send the operations through the engine.
use super::*;

/// Standard ops for a new team: the team, default workflow states and membership of `members`.
pub fn default_team_ops(
    team_id: Uuid,
    name: &str,
    key: &str,
    created_at: i64,
    members: &[Uuid],
) -> Vec<Op> {
    let mut ops = vec![Op::Insert {
        model: ModelKind::Team,
        id: team_id,
        fields: Team {
            id: team_id,
            name: name.into(),
            key: key.into(),
            created_at,
        }
        .to_fields(),
    }];
    let states = [
        ("Backlog", STATE_BACKLOG, "#8b8fa3"),
        ("Todo", STATE_TODO, "#c7c9d6"),
        ("In Progress", STATE_STARTED, "#e5a50a"),
        ("Done", STATE_DONE, "#30a46c"),
        ("Canceled", STATE_CANCELED, "#6e6e80"),
    ];
    let mut prev: Option<String> = None;
    for (i, (n, k, c)) in states.iter().enumerate() {
        let pos = fracindex::between(prev.as_deref(), None);
        prev = Some(pos.clone());
        let id = Uuid::new_v5(&NS, format!("{team_id}/state/{i}").as_bytes());
        ops.push(Op::Insert {
            model: ModelKind::WorkflowState,
            id,
            fields: WorkflowState {
                id,
                team_id,
                name: (*n).into(),
                kind: *k,
                position: pos,
                color: (*c).into(),
            }
            .to_fields(),
        });
    }
    for u in members {
        let id = Uuid::new_v5(&NS, format!("{team_id}/member/{u}").as_bytes());
        ops.push(Op::Insert {
            model: ModelKind::Membership,
            id,
            fields: Membership {
                id,
                user_id: *u,
                team_id: Some(team_id),
                role: ROLE_MEMBER,
            }
            .to_fields(),
        });
    }
    ops
}
