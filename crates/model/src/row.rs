use crate::entities::meta;
use crate::meta::*;
use crate::value::*;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A stored entity: dynamic fields plus the sync groups it is visible in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Row {
    pub model: ModelKind,
    pub id: Uuid,
    pub fields: Fields,
    #[serde(default)]
    pub groups: Vec<Uuid>,
}

impl Row {
    pub fn new(model: ModelKind, id: Uuid, fields: Fields) -> Self {
        Row {
            model,
            id,
            fields,
            groups: vec![],
        }
    }
    pub fn get(&self, f: &str) -> Option<&Value> {
        self.fields.get(f)
    }
    pub fn str(&self, f: &str) -> &str {
        self.fields.get(f).and_then(Value::as_str).unwrap_or("")
    }
    pub fn int(&self, f: &str) -> i64 {
        self.fields.get(f).and_then(Value::as_int).unwrap_or(0)
    }
    pub fn id_field(&self, f: &str) -> Option<Uuid> {
        self.fields.get(f).and_then(Value::as_id)
    }
    pub fn ids(&self, f: &str) -> &[Uuid] {
        self.fields.get(f).and_then(Value::as_ids).unwrap_or(&[])
    }
    pub fn from_entity<E: Entity>(e: &E) -> Row {
        Row::new(E::META.kind, e.id(), e.to_fields())
    }
    pub fn to_entity<E: Entity>(&self) -> Option<E> {
        E::from_fields(&self.fields)
    }
}

/// Deterministic id of the role group `role` in workspace `ws`.
pub fn role_group(ws: Uuid, role: i64) -> Uuid {
    Uuid::new_v5(&NS, format!("{ws}/role/{role}").as_bytes())
}

/// Sync groups a row with these fields belongs to.
pub fn groups_for(model: ModelKind, ws: Uuid, id: Uuid, fields: &Fields) -> Vec<Uuid> {
    let get_id = |f: &str| fields.get(f).and_then(Value::as_id);
    match meta(model).group {
        GroupRule::Workspace => vec![ws],
        GroupRule::Team(f) => get_id(f).into_iter().collect(),
        GroupRule::SelfTeam => vec![id],
        GroupRule::TeamOrWorkspace(f) => vec![get_id(f).unwrap_or(ws)],
        GroupRule::User(f) => get_id(f).into_iter().collect(),
        GroupRule::SharedOrUser { shared, owner } => {
            if matches!(fields.get(shared), Some(Value::Bool(true))) {
                vec![ws]
            } else {
                get_id(owner).into_iter().collect()
            }
        }
    }
}
