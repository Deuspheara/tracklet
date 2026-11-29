//! The client's row types, written from the model's own description of its fields.
//!
//! Owns: `types`, the content of `apps/web/src/api/records.gen.ts`.
use model::*;
use std::fmt::Write;

fn ts_type(ty: FieldType) -> &'static str {
    use FieldType as T;
    match ty {
        T::Id | T::Str => "string",
        T::OptId | T::OptStr => "string | null",
        T::Int => "number",
        T::OptInt => "number | null",
        T::Bool => "boolean",
        T::Ids => "string[]",
        T::Loro => "RichValue",
    }
}

/// One interface per kind of row, and the map from its API name.
pub fn types() -> String {
    let mut out = String::from(
        "// Generated from the model by `bun run api`. Do not edit.\n\
         import type { Line } from \"./generated\";\n\n\
         /** A rich text as read: send `version` back when replacing it. */\n\
         export interface RichValue {\n  lines: Line[];\n  version: string;\n}\n",
    );
    for kind in ModelKind::ALL {
        let _ = write!(out, "\nexport interface {kind:?}Record {{\n");
        for field in meta(*kind).fields {
            let _ = writeln!(out, "  {}: {};", field.name, ts_type(field.ty));
        }
        out.push_str("}\n");
    }
    out.push_str(
        "\n/** Row types by the name the API knows them by. */\nexport interface Records {\n",
    );
    for kind in ModelKind::ALL {
        let _ = writeln!(out, "  {}: {kind:?}Record;", kind.name());
    }
    out.push_str("}\n");
    out
}
