//! Requests to change rows, turned into the operations the sync engine applies.
//!
//! The request is one transaction: all of it applies or none. What a new row leaves unsaid is
//! filled here (who made it, when, empty values); the engine checks everything else.
//! Owns: `POST records`.
use super::{ids, model_named, value};
use crate::error::*;
use crate::web::common::ErrorBody;
use crate::web::issues::present;
use crate::web::rich::{self, Line};
use crate::web::workspace::Workspace;
use axum::{Json, http::StatusCode};
use model::*;
use protocol::Op;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json_};
use utoipa::ToSchema;
use uuid::Uuid;

/// Most writes one request may hold.
const WRITES_MAX: usize = 200;

#[derive(Deserialize, ToSchema)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Write {
    /// A new row.
    Insert {
        model: String,
        id: Option<Uuid>,
        #[serde(default)]
        #[schema(value_type = Object)]
        fields: Map<String, Json_>,
    },
    /// Change the row if it exists, else create it.
    Put {
        model: String,
        id: Option<Uuid>,
        #[schema(value_type = Object)]
        fields: Map<String, Json_>,
    },
    /// Change some fields of a row.
    Update {
        model: String,
        id: Uuid,
        #[schema(value_type = Object)]
        fields: Map<String, Json_>,
    },
    /// Remove a row, named by its id, or, for a row whose id is derived (a person's avatar, a
    /// project's icon), by the fields that name it.
    Delete {
        model: String,
        id: Option<Uuid>,
        #[serde(default)]
        #[schema(value_type = Object)]
        fields: Map<String, Json_>,
    },
    Archive {
        model: String,
        id: Uuid,
    },
    Unarchive {
        model: String,
        id: Uuid,
    },
    /// Replace a rich text, unless it changed since `base_version`.
    Text {
        model: String,
        id: Uuid,
        field: String,
        lines: Vec<Line>,
        base_version: Option<String>,
    },
}

#[derive(Deserialize, ToSchema)]
pub struct WriteBatch {
    pub writes: Vec<Write>,
}

#[derive(Serialize, ToSchema)]
pub struct Written {
    /// The row of each write, in the order given.
    pub ids: Vec<Uuid>,
    /// What each `text` write left standing, in the order given: the `base_version` of the next.
    pub versions: Vec<String>,
}

/// Change rows, all together.
#[utoipa::path(post, path = "/workspaces/{ws}/records", operation_id = "writeRecords",
    params(("ws" = Uuid, Path)),
    request_body = WriteBatch,
    responses((status = 200, body = Written), (status = 400, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn write_records(
    mut ws: Workspace,
    Json(batch): Json<WriteBatch>,
) -> ApiResult<Json<Written>> {
    if batch.writes.len() > WRITES_MAX {
        return Err(ApiError::bad("too many writes at once"));
    }
    let mut plan = Plan {
        ws: &ws,
        ops: vec![],
        ids: vec![],
        texts: vec![],
    };
    for write in batch.writes {
        plan.add(write)?;
    }
    let Plan {
        ops, ids, texts, ..
    } = plan;
    ws.write(ops).await?;
    let versions = texts
        .into_iter()
        .filter_map(|(model, id, field)| {
            let stored = present::stored(ws.row(model, id)?, &field);
            Some(rich::version(&rich::read(stored)))
        })
        .collect();
    Ok(Json(Written { ids, versions }))
}

struct Plan<'a> {
    ws: &'a Workspace,
    ops: Vec<Op>,
    ids: Vec<Uuid>,
    /// The rich texts written, to say what became of them.
    texts: Vec<(ModelKind, Uuid, String)>,
}

impl Plan<'_> {
    fn add(&mut self, write: Write) -> ApiResult<()> {
        match write {
            Write::Insert { model, id, fields } => {
                let model = model_named(&model)?;
                let fields = parse(model, &fields)?;
                self.insert(model, id, fields)
            }
            Write::Put { model, id, fields } => {
                let model = model_named(&model)?;
                let fields = parse(model, &fields)?;
                let known = id.or_else(|| ids::derived(model, self.ws.id(), &fields));
                match known.filter(|id| self.ws.row(model, *id).is_some()) {
                    // Only what can change: the fields that name the row are as they were.
                    Some(id) => {
                        self.update(model, id, changed(self.ws.row(model, id), fields));
                        Ok(())
                    }
                    None => self.insert(model, known, fields),
                }
            }
            Write::Update { model, id, fields } => {
                let model = model_named(&model)?;
                let fields = parse(model, &fields)?;
                if fields.values().any(|v| matches!(v, Value::Bytes(_))) {
                    return Err(ApiError::bad("change rich text with a `text` write"));
                }
                self.update(model, id, fields);
                Ok(())
            }
            Write::Delete { model, id, fields } => {
                let model = model_named(&model)?;
                let id = match id {
                    Some(id) => id,
                    None => {
                        let fields = parse(model, &fields)?;
                        ids::derived(model, self.ws.id(), &fields)
                            .ok_or_else(|| ApiError::bad("name the row to delete by its id"))?
                    }
                };
                self.push(id, Op::Delete { model, id });
                Ok(())
            }
            Write::Archive { model, id } => {
                self.push(
                    id,
                    Op::Archive {
                        model: model_named(&model)?,
                        id,
                    },
                );
                Ok(())
            }
            Write::Unarchive { model, id } => {
                self.push(
                    id,
                    Op::Unarchive {
                        model: model_named(&model)?,
                        id,
                    },
                );
                Ok(())
            }
            Write::Text {
                model,
                id,
                field,
                lines,
                base_version,
            } => self.text(model_named(&model)?, id, field, &lines, base_version),
        }
    }

    fn push(&mut self, id: Uuid, op: Op) {
        self.ids.push(id);
        self.ops.push(op);
    }

    fn update(&mut self, model: ModelKind, id: Uuid, fields: Fields) {
        self.ids.push(id);
        if !fields.is_empty() {
            self.ops.push(Op::Update { model, id, fields });
        }
    }

    fn insert(&mut self, model: ModelKind, id: Option<Uuid>, mut fields: Fields) -> ApiResult<()> {
        let me = self.ws.user_id();
        for field in meta(model).fields {
            if fields.contains_key(field.name) || field.name == "id" {
                continue;
            }
            let given = match field.name {
                "created_at" => Some(Value::Int(self.ws.now_ms())),
                "creator_id" | "author_id" | "actor_id" => Some(Value::Id(me)),
                "owner_id" | "user_id" if field.ty == FieldType::Id => Some(Value::Id(me)),
                "queue_id" => Some(Value::Id(self.ws.id())),
                "team_id" if field.ty == FieldType::Id => self.team_above(&fields),
                "position" | "sort_key" => {
                    Some(Value::Str(self.last_key(model, &fields, field.name)))
                }
                _ => None,
            };
            let filled = match given {
                Some(v) => v,
                None => value::empty(field.ty)?
                    .ok_or_else(|| ApiError::bad(format!("`{}` is required", field.name)))?,
            };
            fields.insert(field.name.to_string(), filled);
        }
        let id = id
            .or_else(|| ids::derived(model, self.ws.id(), &fields))
            .unwrap_or_else(Uuid::now_v7);
        fields.insert("id".into(), Value::Id(id));
        self.push(id, Op::Insert { model, id, fields });
        Ok(())
    }

    /// The team of the row a new child hangs off.
    fn team_above(&self, fields: &Fields) -> Option<Value> {
        let parents = [
            ("issue_id", ModelKind::Issue),
            ("cycle_id", ModelKind::Cycle),
            ("document_id", ModelKind::Document),
        ];
        parents.iter().find_map(|(field, model)| {
            let parent = fields.get(*field).and_then(Value::as_id)?;
            let team = self.ws.row(*model, parent)?.id_field("team_id")?;
            Some(Value::Id(team))
        })
    }

    /// A position after the last of the new row's siblings (statuses of a team, milestones of a
    /// project, issues of a team).
    fn last_key(&self, model: ModelKind, fields: &Fields, key: &str) -> String {
        let siblings_by = ["project_id", "team_id"]
            .into_iter()
            .filter_map(|f| Some((f, fields.get(f)?.as_id()?)))
            .next();
        let last = self
            .ws
            .rows(model)
            .filter(|r| siblings_by.is_none_or(|(f, id)| r.id_field(f) == Some(id)))
            .map(|r| r.str(key))
            .max();
        fracindex::between(last, None)
    }

    fn text(
        &mut self,
        model: ModelKind,
        id: Uuid,
        field: String,
        lines: &[Line],
        base_version: Option<String>,
    ) -> ApiResult<()> {
        let row = self
            .ws
            .row(model, id)
            .ok_or_else(|| ApiError::not_found("not found"))?;
        let stored = match row.get(&field) {
            Some(Value::Bytes(b)) => b,
            _ => return Err(ApiError::bad(format!("`{field}` is not rich text"))),
        };
        let current = rich::read(stored);
        if current == lines {
            self.ids.push(id);
            self.texts.push((model, id, field));
            return Ok(());
        }
        if base_version.is_some_and(|base| base != rich::version(&current)) {
            return Err(ApiError(
                StatusCode::CONFLICT,
                "the text changed since you opened it".into(),
            ));
        }
        let update = rich::replacement(stored, lines)?;
        self.texts.push((model, id, field.clone()));
        self.push(
            id,
            Op::LoroUpdate {
                model,
                id,
                field,
                update,
            },
        );
        Ok(())
    }
}

/// The given JSON fields as stored values; unknown names are refused.
fn parse(model: ModelKind, fields: &Map<String, Json_>) -> ApiResult<Fields> {
    fields
        .iter()
        .map(|(name, json)| {
            let field = meta(model)
                .field(name)
                .ok_or_else(|| ApiError::bad(format!("{} has no `{name}`", model.name())))?;
            Ok((name.clone(), value::stored(field, json)?))
        })
        .collect()
}

/// The fields that differ from the row as it stands.
fn changed(row: Option<&Row>, fields: Fields) -> Fields {
    fields
        .into_iter()
        .filter(|(name, v)| {
            !matches!(v, Value::Bytes(_)) && row.is_none_or(|r| r.get(name) != Some(v))
        })
        .collect()
}
