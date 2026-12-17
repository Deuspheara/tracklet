//! Validation rules shared by clients (to avoid rejections) and the server (authoritative).
use crate::avatar::{CHARACTERS, FACES, PROJECT_ICONS};
use crate::entities::{
    ESTIMATE_FIBONACCI, ESTIMATE_TSHIRT, INHERIT_ALL, MAX_DASHBOARD_BYTES, meta,
};
use crate::meta::*;
use crate::reaction::{has_canonical_id, valid_emoji};
use crate::value::*;

pub const MAX_TITLE: usize = 500;
pub const MAX_NAME: usize = 120;
pub const MAX_RICH_BYTES: usize = 1 << 20;
/// Longest a saved draft's data may be.
pub const MAX_DRAFT_BYTES: usize = 200_000;
pub const MAX_OPS_PER_TX: usize = 200;

#[derive(Debug, thiserror::Error, PartialEq, Eq, Clone)]
pub enum ValidationError {
    #[error("unknown field `{0}` on {1}")]
    UnknownField(String, &'static str),
    #[error("field `{0}` has the wrong type")]
    WrongType(String),
    #[error("missing required field `{0}`")]
    Missing(&'static str),
    #[error("{0}")]
    Rule(String),
}

fn rule(s: impl Into<String>) -> Result<(), ValidationError> {
    Err(ValidationError::Rule(s.into()))
}

/// Whether `name` can be joined onto a directory on any computer and stay in it. Apps save an
/// attachment under its stored name, so it may not point elsewhere or hide itself.
pub fn is_plain_file_name(name: &str) -> bool {
    !name.trim().is_empty()
        && !name.starts_with('.')
        && !name.contains(['/', '\\'])
        && !name.chars().any(char::is_control)
        // Joined on Windows, `C:x` replaces the whole path. Other colons are ordinary.
        && !matches!(name.as_bytes(), [drive, b':', ..] if drive.is_ascii_alphabetic())
}

/// What a refused file name is told, by the sync engine and the upload endpoint alike.
pub const PLAIN_FILE_NAME: &str =
    "file names cannot start with a dot or contain slashes or control characters";

/// Validate `fields` for `kind`. For inserts every field must be present.
pub fn validate_fields(
    kind: ModelKind,
    fields: &Fields,
    insert: bool,
) -> Result<(), ValidationError> {
    let m = meta(kind);
    for (k, v) in fields {
        let f = m
            .field(k)
            .ok_or_else(|| ValidationError::UnknownField(k.clone(), kind.name()))?;
        if !f.ty.accepts(v) {
            return Err(ValidationError::WrongType(k.clone()));
        }
    }
    if insert {
        for f in m.fields {
            if !fields.contains_key(f.name) {
                return Err(ValidationError::Missing(f.name));
            }
        }
    }
    if let Some(Value::Int(p)) = fields.get("priority")
        && !(0..=4).contains(p)
    {
        return rule("priority must be between 0 and 4");
    }
    if let Some(Value::Int(e)) = fields.get("estimate")
        && *e < 0
    {
        return rule("estimate must be >= 0");
    }
    if kind == ModelKind::TeamEstimate
        && let Some(Value::Int(s)) = fields.get("scale")
        && !(ESTIMATE_FIBONACCI..=ESTIMATE_TSHIRT).contains(s)
    {
        return rule("unknown estimate scale");
    }
    if kind == ModelKind::Reaction {
        if let Some(Value::Str(e)) = fields.get("emoji")
            && !valid_emoji(e)
        {
            return rule("a reaction must be one emoji");
        }
        if insert && !has_canonical_id(fields) {
            return rule("reaction id must derive from its author, target and emoji");
        }
    }
    if kind == ModelKind::IssueTemplate
        && let Some(broken) = crate::template::broken_rule(fields)
    {
        return rule(broken);
    }
    if matches!(kind, ModelKind::Document | ModelKind::DocumentVersion)
        && matches!(fields.get("title"), Some(Value::Str(t)) if t.chars().count() > MAX_TITLE)
    {
        return rule("title too long");
    }
    if kind == ModelKind::TeamProfile {
        let long = |f: &str| matches!(fields.get(f), Some(Value::Str(v)) if v.len() > 40);
        if long("icon") || long("color") {
            return rule("unknown team icon or colour");
        }
        if matches!(fields.get("inherits"), Some(Value::Int(v)) if !(0..=INHERIT_ALL).contains(v)) {
            return rule("unknown inheritance");
        }
    }
    let unknown = |field: &str, list: &[&str]| matches!(fields.get(field), Some(Value::Str(v)) if !list.contains(&v.as_str()));
    if kind == ModelKind::UserAvatar
        && (unknown("character", &CHARACTERS) || unknown("face", &FACES))
    {
        return rule("unknown character or face");
    }
    if kind == ModelKind::ProjectIcon && unknown("icon", &PROJECT_ICONS) {
        return rule("unknown project icon");
    }
    if kind == ModelKind::UserBlock
        && matches!((fields.get("user_id"), fields.get("blocked_id")), (Some(a), Some(b)) if a == b)
    {
        return rule("you cannot block yourself");
    }
    if kind == ModelKind::Dashboard
        && matches!(fields.get("tiles"), Some(Value::Str(t)) if t.len() > MAX_DASHBOARD_BYTES)
    {
        return rule("too many charts");
    }
    if kind == ModelKind::SavedDraft
        && matches!(fields.get("data"), Some(Value::Str(d)) if d.len() > MAX_DRAFT_BYTES)
    {
        return rule("draft too large");
    }
    if kind == ModelKind::DocumentComment {
        if matches!(fields.get("body"), Some(Value::Str(b)) if b.trim().is_empty() || b.chars().count() > 20_000)
        {
            return rule("a comment must be 1..=20000 chars");
        }
        if matches!(fields.get("quote"), Some(Value::Str(q)) if q.chars().count() > 2_000) {
            return rule("quoted text too long");
        }
    }
    if let Some(broken) = crate::recurrence::broken_rule(kind, fields) {
        return rule(broken);
    }
    if let Some(broken) = crate::git::broken_rule(kind, fields, insert) {
        return rule(broken);
    }
    if let Some(broken) = crate::initiative::broken_rule(kind, fields, insert) {
        return rule(broken);
    }
    if let Some(broken) = crate::workspace::broken_rule(kind, fields) {
        return rule(broken);
    }
    if let Some(broken) = crate::checkpoint::broken_rule(kind, fields) {
        return rule(broken);
    }
    if kind == ModelKind::Issue
        && let Some(Value::Str(t)) = fields.get("title")
    {
        if t.trim().is_empty() {
            return rule("title must not be empty");
        }
        if t.chars().count() > MAX_TITLE {
            return rule("title too long");
        }
    }
    if kind == ModelKind::Attachment
        && let Some(Value::Str(n)) = fields.get("filename")
        && !is_plain_file_name(n)
    {
        return rule(PLAIN_FILE_NAME);
    }
    if let Some(Value::Str(n)) = fields.get("name")
        && (n.trim().is_empty() || n.chars().count() > MAX_NAME)
    {
        return rule("name must be 1..=120 chars");
    }
    for v in fields.values() {
        if let Value::Bytes(b) = v
            && b.len() > MAX_RICH_BYTES
        {
            return rule("rich text too large");
        }
    }
    Ok(())
}
