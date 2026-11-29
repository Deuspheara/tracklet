//! Pure functions applying operations to rows (used for optimistic apply and rebase).
use model::*;
use protocol::Op;

/// Apply a client op on top of `base`. Missing rows make updates no-ops (delete wins).
pub fn apply_op(base: Option<Row>, op: &Op, ws: uuid::Uuid, client_ts: i64) -> Option<Row> {
    match op {
        Op::Insert { model, id, fields } => match base {
            // The server already has it: server values win.
            Some(r) => Some(r),
            None => {
                let mut f = fields.clone();
                f.insert("id".into(), Value::Id(*id));
                let mut row = Row::new(*model, *id, f);
                row.groups = groups_for(*model, ws, *id, &row.fields);
                Some(row)
            }
        },
        Op::Update { model, id, fields } => {
            let mut r = base?;
            debug_assert_eq!((r.model, r.id), (*model, *id));
            r.fields.extend(fields.clone());
            r.groups = groups_for(r.model, ws, r.id, &r.fields);
            Some(r)
        }
        Op::LoroUpdate { field, update, .. } => {
            let mut r = base?;
            let cur = match r.fields.get(field) {
                Some(Value::Bytes(b)) => b.clone(),
                _ => vec![],
            };
            r.fields
                .insert(field.clone(), Value::Bytes(richtext::merge(&cur, update)));
            Some(r)
        }
        Op::Delete { .. } => None,
        Op::Archive { .. } => {
            let mut r = base?;
            r.fields.insert("archived_at".into(), Value::Int(client_ts));
            Some(r)
        }
        Op::Unarchive { .. } => {
            let mut r = base?;
            r.fields.insert("archived_at".into(), Value::Null);
            Some(r)
        }
    }
}

/// The op that undoes `op` given the row as it was before.
pub fn inverse_of(before: Option<&Row>, op: &Op) -> Option<Op> {
    match op {
        Op::Insert { model, id, .. } => before.is_none().then_some(Op::Delete {
            model: *model,
            id: *id,
        }),
        Op::Update { model, id, fields } => before.map(|r| Op::Update {
            model: *model,
            id: *id,
            fields: fields
                .keys()
                .map(|k| (k.clone(), r.fields.get(k).cloned().unwrap_or(Value::Null)))
                .collect(),
        }),
        Op::Delete { model, id } => before.map(|r| Op::Insert {
            model: *model,
            id: *id,
            fields: r.fields.clone(),
        }),
        Op::Archive { model, id } => before.map(|_| Op::Unarchive {
            model: *model,
            id: *id,
        }),
        Op::Unarchive { model, id } => before.map(|_| Op::Archive {
            model: *model,
            id: *id,
        }),
        Op::LoroUpdate { .. } => None,
    }
}

/// Merge server-sent changed fields into a row. Rich-text fields carry update bytes and merge.
pub fn merge_server_fields(row: &mut Row, data: &Fields) {
    for (k, v) in data {
        let is_loro = meta(row.model)
            .field(k)
            .is_some_and(|f| f.ty == FieldType::Loro);
        match (is_loro, v) {
            (true, Value::Bytes(upd)) => {
                let cur = match row.fields.get(k) {
                    Some(Value::Bytes(b)) => b.clone(),
                    _ => vec![],
                };
                row.fields
                    .insert(k.clone(), Value::Bytes(richtext::merge(&cur, upd)));
            }
            _ => {
                row.fields.insert(k.clone(), v.clone());
            }
        }
    }
}
