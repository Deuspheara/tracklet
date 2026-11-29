//! Stored values and the JSON that stands for them, by the type each field declares.
//!
//! Owns: `row`, `stored`, `empty`.
use crate::error::{ApiError, ApiResult};
use crate::web::rich::{self, Line};
use model::*;
use serde_json::{Map, Value as Json_, json};
use uuid::Uuid;

/// A row as the client reads it.
pub fn row(row: &Row) -> Map<String, Json_> {
    let mut object = Map::new();
    for field in meta(row.model).fields {
        let value = match row.get(field.name) {
            None | Some(Value::Null) => Json_::Null,
            Some(Value::Bool(b)) => json!(b),
            Some(Value::Int(i)) => json!(i),
            Some(Value::Str(s)) => json!(s),
            Some(Value::Id(id)) => json!(id),
            Some(Value::Ids(ids)) => json!(ids),
            Some(Value::Bytes(bytes)) => {
                let lines = rich::read(bytes);
                json!({ "version": rich::version(&lines), "lines": lines })
            }
        };
        object.insert(field.name.to_string(), value);
    }
    object.insert("id".into(), json!(row.id));
    object
}

/// The value of `field` that `json` stands for.
pub fn stored(field: &FieldMeta, json: &Json_) -> ApiResult<Value> {
    use FieldType as T;
    let wrong = || ApiError::bad(format!("`{}` has the wrong type", field.name));
    let id = |j: &Json_| j.as_str().and_then(|s| Uuid::parse_str(s).ok());
    if json.is_null() {
        return match field.ty {
            T::OptId | T::OptStr | T::OptInt => Ok(Value::Null),
            _ => Err(wrong()),
        };
    }
    Ok(match field.ty {
        T::Id | T::OptId => Value::Id(id(json).ok_or_else(wrong)?),
        T::Str | T::OptStr => Value::Str(json.as_str().ok_or_else(wrong)?.to_string()),
        T::Int | T::OptInt => Value::Int(json.as_i64().ok_or_else(wrong)?),
        T::Bool => Value::Bool(json.as_bool().ok_or_else(wrong)?),
        T::Ids => Value::Ids(
            json.as_array()
                .ok_or_else(wrong)?
                .iter()
                .map(|j| id(j).ok_or_else(wrong))
                .collect::<ApiResult<_>>()?,
        ),
        T::Loro => {
            let lines: Vec<Line> = serde_json::from_value(json.clone()).map_err(|_| wrong())?;
            Value::Bytes(rich::snapshot(&lines)?)
        }
    })
}

/// What a field of a new row holds when nothing was said about it, if it may be left unsaid.
pub fn empty(ty: FieldType) -> ApiResult<Option<Value>> {
    use FieldType as T;
    Ok(match ty {
        T::Id => None,
        T::OptId | T::OptStr | T::OptInt => Some(Value::Null),
        T::Str => Some(Value::Str(String::new())),
        T::Int => Some(Value::Int(0)),
        T::Bool => Some(Value::Bool(false)),
        T::Ids => Some(Value::Ids(vec![])),
        T::Loro => Some(Value::Bytes(rich::snapshot(&[])?)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(ty: FieldType) -> FieldMeta {
        FieldMeta {
            name: "f",
            ty,
            reference: None,
            indexed: false,
        }
    }

    #[test]
    fn each_type_takes_only_its_own_json() {
        let id = Uuid::from_u128(1);
        let read = |ty, j: Json_| stored(&field(ty), &j).ok();
        assert_eq!(read(FieldType::Id, json!(id)), Some(Value::Id(id)));
        assert_eq!(read(FieldType::Id, json!(null)), None);
        assert_eq!(read(FieldType::OptId, json!(null)), Some(Value::Null));
        assert_eq!(read(FieldType::Id, json!("nope")), None);
        assert_eq!(read(FieldType::Int, json!(3)), Some(Value::Int(3)));
        assert_eq!(read(FieldType::Int, json!(1.5)), None);
        assert_eq!(read(FieldType::Str, json!(3)), None);
        assert_eq!(read(FieldType::Ids, json!([id, "x"])), None);
        assert!(matches!(
            read(FieldType::Loro, json!([])),
            Some(Value::Bytes(_))
        ));
    }

    #[test]
    fn a_row_reads_back_with_every_field() {
        let id = Uuid::from_u128(2);
        let label = Row::new(
            ModelKind::Label,
            id,
            Fields::from([("name".to_string(), Value::Str("Bug".into()))]),
        );
        let json = row(&label);
        assert_eq!(json["id"], json!(id));
        assert_eq!(json["name"], "Bug");
        assert_eq!(json["team_id"], Json_::Null);
    }
}
