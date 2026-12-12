//! Names and keys a caller gives, turned into ids.
//!
//! Owns: `resolve_delegate`, `resolve_team`, `resolve_issue`, `resolve_state`.
//! Must not: write anything, or look outside the given `View`.
use super::*;

/// The delegates a `delegate` filter accepts: `None` for "none", the caller for "me", else the
/// agent of that id, or every agent of that name (ignoring case). Not an agent: refused.
pub(super) fn resolve_delegate(v: &View, d: &str, me: Uuid) -> ApiResult<Vec<Option<Uuid>>> {
    let d = d.trim();
    if d.eq_ignore_ascii_case("none") {
        return Ok(vec![None]);
    }
    if d.eq_ignore_ascii_case("me") {
        return Ok(vec![Some(me)]);
    }
    let agents = v
        .of(ModelKind::User)
        .filter(|u| u.int("kind") == USER_AGENT);
    let found: Vec<Option<Uuid>> = match Uuid::parse_str(d) {
        Ok(id) => agents.filter(|u| u.id == id).map(|u| Some(u.id)).collect(),
        Err(_) => agents
            .filter(|u| u.str("name").trim().eq_ignore_ascii_case(d))
            .map(|u| Some(u.id))
            .collect(),
    };
    if found.is_empty() {
        return Err(ApiError::bad(format!(
            "no agent \"{d}\": give an agent's id or name, \"me\" or \"none\" (list_members)"
        )));
    }
    Ok(found)
}

pub(crate) fn resolve_team(v: &View, t: &str) -> Option<Uuid> {
    if let Ok(id) = Uuid::parse_str(t) {
        return v.get(ModelKind::Team, id).map(|r| r.id);
    }
    v.of(ModelKind::Team)
        .find(|r| r.str("key").eq_ignore_ascii_case(t))
        .map(|r| r.id)
}

pub(crate) fn resolve_issue(v: &View, id_or_key: &str) -> Option<Row> {
    if let Ok(id) = Uuid::parse_str(id_or_key) {
        return v.get(ModelKind::Issue, id).cloned();
    }
    let (key, num) = id_or_key.rsplit_once('-')?;
    let num: i64 = num.parse().ok()?;
    let team = resolve_team(v, key)?;
    v.unordered(ModelKind::Issue)
        .filter(|r| r.id_field("team_id") == Some(team) && r.int("number") == num)
        .min_by_key(|r| (r.int("created_at"), r.id))
        .cloned()
}

pub(super) fn resolve_state(v: &View, team: Uuid, s: &str) -> Option<Uuid> {
    if let Ok(id) = Uuid::parse_str(s) {
        return v.get(ModelKind::WorkflowState, id).map(|r| r.id);
    }
    v.of(ModelKind::WorkflowState)
        .find(|r| r.id_field("team_id") == Some(team) && r.str("name").eq_ignore_ascii_case(s))
        .map(|r| r.id)
}
