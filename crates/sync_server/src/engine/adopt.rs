//! Maintenance: bring the rows of a workspace (read from another server's database) into a
//! workspace here, keeping ids, issue numbers, dates, comments and history. Used to move a tracker
//! from one server to another.
//!
//! Ids that name the source workspace, or an account that has another id here, are rewritten in
//! fields and sync groups, with the ids derived from them. Rows are written without log entries:
//! the caller makes clients load the workspace afresh.
//! Owns: `Adoption`, `AdoptReport`, `Engine::adopt`. Entry point: `server --adopt-workspace`.
use super::{Engine, EngineError};
use model::{
    CONNECTOR_ACTORS, ModelKind, NS, ROLE_GUEST, ROLE_OWNER, Row, Value, automation_actor_id,
    connector_actor_id, reaction_id, role_group,
};
use std::collections::{BTreeMap, HashMap};
use uuid::Uuid;

/// What to bring in.
pub struct Adoption {
    /// The workspace the rows come from.
    pub source: Uuid,
    pub rows: Vec<Row>,
    /// Source account id to the account's id here (equal ids may be left out).
    pub accounts: HashMap<Uuid, Uuid>,
    /// Issue and cycle number counters of the source, by key.
    pub counters: Vec<(Uuid, i64)>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct AdoptReport {
    /// Rows written (or to be written), by model name.
    pub added: BTreeMap<&'static str, usize>,
    /// Rows this workspace already has.
    pub kept: usize,
}

fn derived(name: String) -> Uuid {
    Uuid::new_v5(&NS, name.as_bytes())
}

/// Every id that changes on the way from `a.source` to `ws`.
fn id_map(ws: Uuid, a: &Adoption) -> HashMap<Uuid, Uuid> {
    let mut ids = HashMap::from([
        (a.source, ws),
        (automation_actor_id(a.source), automation_actor_id(ws)),
    ]);
    for (provider, _) in CONNECTOR_ACTORS {
        ids.insert(
            connector_actor_id(a.source, provider),
            connector_actor_id(ws, provider),
        );
    }
    for role in ROLE_GUEST..=ROLE_OWNER {
        ids.insert(role_group(a.source, role), role_group(ws, role));
    }
    let teams = a.rows.iter().filter(|r| r.model == ModelKind::Team);
    let teams: Vec<Uuid> = teams.map(|r| r.id).collect();
    for (&old, &new) in a.accounts.iter().filter(|(old, new)| old != new) {
        ids.insert(old, new);
        // The workspace membership and team memberships are named after the account.
        ids.insert(derived(format!("{old}/ws")), derived(format!("{new}/ws")));
        for t in &teams {
            ids.insert(
                derived(format!("{t}/member/{old}")),
                derived(format!("{t}/member/{new}")),
            );
        }
    }
    ids
}

fn rewrite(mut row: Row, ids: &HashMap<Uuid, Uuid>) -> Row {
    let to = |id: Uuid| ids.get(&id).copied().unwrap_or(id);
    row.id = to(row.id);
    for value in row.fields.values_mut() {
        match value {
            Value::Id(id) => *id = to(*id),
            Value::Ids(list) => list.iter_mut().for_each(|id| *id = to(*id)),
            // History keeps ids as text.
            Value::Str(s) => {
                if let Some(new) = Uuid::parse_str(s).ok().and_then(|id| ids.get(&id)) {
                    *s = new.to_string();
                }
            }
            _ => {}
        }
    }
    row.groups.iter_mut().for_each(|g| *g = to(*g));
    if row.model == ModelKind::Reaction
        && let (Some(user), Some(issue)) = (row.id_field("user_id"), row.id_field("issue_id"))
    {
        let id = reaction_id(user, issue, row.id_field("comment_id"), row.str("emoji"));
        row.id = id;
        row.fields.insert("id".into(), Value::Id(id));
    }
    row
}

impl Engine {
    /// Add the rows of `a` to `ws` under its write lock; without `apply` only report. The
    /// workspace row itself, and people and memberships `ws` already has, are left as they are.
    /// Any other row that exists with different contents, or a team key already in use, refuses
    /// the whole adoption.
    pub async fn adopt(
        &self,
        ws: Uuid,
        a: Adoption,
        apply: bool,
    ) -> Result<AdoptReport, EngineError> {
        let ids = id_map(ws, &a);
        let mut st = self.store.begin(ws).await?;
        st.lock().await?;
        let here: HashMap<(ModelKind, Uuid), Row> = st
            .all()
            .await?
            .into_iter()
            .map(|r| ((r.model, r.id), r))
            .collect();
        let keys: Vec<String> = here
            .values()
            .filter(|r| r.model == ModelKind::Team)
            .map(|r| r.str("key").to_uppercase())
            .collect();
        let mut report = AdoptReport::default();
        for row in a.rows {
            if row.model == ModelKind::Workspace {
                continue;
            }
            let row = rewrite(row, &ids);
            if let Some(old) = here.get(&(row.model, row.id)) {
                let person = matches!(row.model, ModelKind::User | ModelKind::Membership);
                if person || old.fields == row.fields {
                    report.kept += 1;
                    continue;
                }
                return Err(EngineError::BadRequest(format!(
                    "{} {} already exists with other contents",
                    row.model.name(),
                    row.id
                )));
            }
            if row.model == ModelKind::Team && keys.contains(&row.str("key").to_uppercase()) {
                return Err(EngineError::BadRequest(format!(
                    "a team with the key {} already exists",
                    row.str("key")
                )));
            }
            *report.added.entry(row.model.name()).or_default() += 1;
            if apply {
                st.put(row).await?;
            }
        }
        if apply {
            // Counters belong to the teams that just arrived; a second run adds nothing.
            if report.added.contains_key(ModelKind::Team.name()) {
                for (key, value) in a.counters {
                    for _ in 0..value {
                        st.next_number(*ids.get(&key).unwrap_or(&key)).await?;
                    }
                }
            }
            st.commit().await?;
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_of_the_workspace_and_of_moved_accounts_are_rewritten() {
        let u = Uuid::from_u128;
        let (source, ws, old, new, team) = (u(1), u(2), u(3), u(4), u(5));
        let adoption = Adoption {
            source,
            rows: vec![Row::new(ModelKind::Team, team, Default::default())],
            accounts: HashMap::from([(old, new)]),
            counters: vec![],
        };
        let ids = id_map(ws, &adoption);
        let mut member = Row::new(
            ModelKind::Membership,
            derived(format!("{team}/member/{old}")),
            [
                ("user_id".to_string(), Value::Id(old)),
                ("team_id".to_string(), Value::Id(team)),
                ("was".to_string(), Value::Str(old.to_string())),
                ("list".to_string(), Value::Ids(vec![old, team])),
            ]
            .into_iter()
            .collect(),
        );
        member.groups = vec![source, team, role_group(source, 1)];
        let got = rewrite(member, &ids);
        assert_eq!(got.id, derived(format!("{team}/member/{new}")));
        assert_eq!(got.id_field("user_id"), Some(new));
        assert_eq!(got.id_field("team_id"), Some(team));
        assert_eq!(got.str("was"), new.to_string());
        assert_eq!(got.ids("list"), [new, team]);
        assert_eq!(got.groups, [ws, team, role_group(ws, 1)]);
    }
}
