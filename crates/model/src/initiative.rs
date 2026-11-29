//! Initiatives (goals above projects): their statuses, the id of a project membership and the
//! rules their rows must keep.
//!
//! Owns: `INITIATIVE_*`, `initiative_project_id`, `MAX_INITIATIVE_TEXT`,
//! `MAX_INITIATIVE_DEPTH`, the initiative validation rules.
//! Not allowed: IO.
use crate::entities::initiative_plan_id;
use crate::meta::{ModelKind, NS};
use crate::validate::MAX_TITLE;
use crate::value::{Fields, Value};
use uuid::Uuid;

// Initiative.status
pub const INITIATIVE_PLANNED: i64 = 0;
pub const INITIATIVE_ACTIVE: i64 = 1;
pub const INITIATIVE_COMPLETED: i64 = 2;
pub const INITIATIVE_PROPOSED: i64 = 3;
pub const INITIATIVE_CANCELED: i64 = 4;

/// Most levels of initiatives, one under the other.
pub const MAX_INITIATIVE_DEPTH: usize = 5;

/// Longest initiative description or update body, in characters.
pub const MAX_INITIATIVE_TEXT: usize = 50_000;

/// The one row id that puts `project` in `initiative`.
pub fn initiative_project_id(initiative: Uuid, project: Uuid) -> Uuid {
    Uuid::new_v5(
        &NS,
        format!("initiative_project:{initiative}:{project}").as_bytes(),
    )
}

/// The rule the `fields` of an initiative model break, if any (`None` for other models).
pub(crate) fn broken_rule(kind: ModelKind, fields: &Fields, insert: bool) -> Option<&'static str> {
    let longer = |f: &str, max: usize| {
        fields
            .get(f)
            .and_then(Value::as_str)
            .is_some_and(|t| t.chars().count() > max)
    };
    let outside = |f: &str, max: i64| {
        fields
            .get(f)
            .and_then(Value::as_int)
            .is_some_and(|v| !(0..=max).contains(&v))
    };
    match kind {
        ModelKind::Initiative => {
            if outside("status", INITIATIVE_CANCELED) {
                return Some("unknown initiative status");
            }
            if longer("summary", MAX_TITLE) {
                return Some("summary too long");
            }
            longer("description", MAX_INITIATIVE_TEXT).then_some("description too long")
        }
        ModelKind::InitiativeUpdate => {
            // On track, at risk, off track.
            if outside("health", 2) {
                return Some("unknown health");
            }
            longer("body", MAX_INITIATIVE_TEXT).then_some("update too long")
        }
        ModelKind::InitiativePlan => {
            let id = |f: &str| fields.get(f).and_then(Value::as_id);
            if id("parent_id").is_some() && id("parent_id") == id("initiative_id") {
                return Some("an initiative cannot be under itself");
            }
            let canonical = id("initiative_id").map(initiative_plan_id);
            (insert && (canonical.is_none() || id("id") != canonical))
                .then_some("the id of an initiative's plan derives from the initiative")
        }
        ModelKind::InitiativeProject if insert => {
            let id = |f: &str| fields.get(f).and_then(Value::as_id);
            let canonical = id("initiative_id")
                .zip(id("project_id"))
                .map(|(i, p)| initiative_project_id(i, p));
            (canonical.is_none() || id("id") != canonical)
                .then_some("membership id must derive from its initiative and project")
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::{Initiative, InitiativeProject, InitiativeUpdate};
    use crate::meta::Entity;
    use crate::row::{Row, groups_for};
    use crate::validate::validate_fields;

    fn initiative() -> Initiative {
        Initiative {
            id: Uuid::new_v4(),
            name: "Self-serve onboarding".into(),
            summary: "New teams start without a call".into(),
            description: "Long form".into(),
            status: INITIATIVE_ACTIVE,
            owner_id: Some(Uuid::new_v4()),
            target_date: Some(1),
            color: "#26b5ce".into(),
            created_at: 5,
            archived_at: None,
        }
    }

    #[test]
    fn initiative_rows_round_trip_into_the_workspace_group() {
        let (t, ws) = (initiative(), Uuid::new_v4());
        let row = Row::new(ModelKind::Initiative, t.id, t.to_fields());
        assert_eq!(row.to_entity::<Initiative>(), Some(t.clone()));
        validate_fields(ModelKind::Initiative, &row.fields, true).unwrap();
        assert_eq!(
            groups_for(ModelKind::Initiative, ws, t.id, &row.fields),
            vec![ws]
        );
    }

    #[test]
    fn initiative_rules_refuse_unknown_statuses_and_long_texts() {
        let bad = |change: fn(&mut Initiative)| {
            let mut t = initiative();
            change(&mut t);
            validate_fields(ModelKind::Initiative, &t.to_fields(), true).is_err()
        };
        assert!(bad(|t| t.status = 5));
        assert!(bad(|t| t.status = -1));
        assert!(bad(|t| t.name = "  ".into()));
        assert!(bad(|t| t.summary = "x".repeat(MAX_TITLE + 1)));
        assert!(bad(|t| t.description = "x".repeat(MAX_INITIATIVE_TEXT + 1)));
        let update = InitiativeUpdate {
            id: Uuid::new_v4(),
            initiative_id: Uuid::new_v4(),
            author_id: Uuid::new_v4(),
            health: 3,
            body: "b".into(),
            created_at: 1,
        };
        assert!(validate_fields(ModelKind::InitiativeUpdate, &update.to_fields(), true).is_err());
    }

    #[test]
    fn initiative_membership_has_one_id_per_pair() {
        let (i, p) = (Uuid::new_v4(), Uuid::new_v4());
        let mut link = InitiativeProject {
            id: initiative_project_id(i, p),
            initiative_id: i,
            project_id: p,
        };
        validate_fields(ModelKind::InitiativeProject, &link.to_fields(), true).unwrap();
        assert_ne!(link.id, initiative_project_id(p, i));
        link.id = Uuid::new_v4();
        assert!(validate_fields(ModelKind::InitiativeProject, &link.to_fields(), true).is_err());
    }
}
