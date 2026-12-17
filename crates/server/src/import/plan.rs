//! From a `Bundle` to the writes that bring it in: what is missing, in an order in which every
//! row's references exist, each issue and comment in its author's name.
//! Owns: `Plan`, `plan`. Not allowed: reading the source or writing.
use super::bundle::{self as source, Bundle, parse_day, parse_instant};
use crate::authz::is_admin;
use model::{Entity as _, *};
use protocol::Op;
use std::collections::{BTreeMap, HashMap, HashSet};
use uuid::Uuid;

/// One transaction: who it is written as, and what for.
pub struct Step {
    pub actor: Uuid,
    pub what: String,
    pub ops: Vec<Op>,
}

#[derive(Default)]
pub struct Plan {
    pub steps: Vec<Step>,
    /// Rows to add, by kind.
    pub added: BTreeMap<&'static str, usize>,
    /// Rows the workspace already has.
    pub kept: usize,
    pub warnings: Vec<String>,
    /// Rows holding text a forge's users wrote, whether this run adds them or an earlier one did.
    pub outside: Vec<Uuid>,
}

impl Plan {
    pub fn report(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .added
            .iter()
            .map(|(what, n)| format!("{n:>5} {what} to add"))
            .collect();
        out.push(format!("{:>5} already there", self.kept));
        out.extend(self.warnings.iter().map(|w| format!("note: {w}")));
        out
    }
}

/// Longest text taken from the source for one description or comment.
const MAX_TEXT: usize = 200_000;

fn cut(text: &str, chars: usize) -> String {
    text.chars().take(chars).collect()
}

fn name_of(text: &str) -> String {
    match text.trim() {
        "" => "Unnamed".into(),
        t => cut(t, MAX_NAME),
    }
}

fn color(text: &str) -> String {
    let hex = text.trim_start_matches('#');
    if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        format!("#{}", hex.to_lowercase())
    } else {
        "#8b8fa3".into()
    }
}

struct Planner<'a> {
    rows: &'a [Row],
    importer: Uuid,
    source: &'a str,
    existing: HashSet<Uuid>,
    plan: Plan,
}

impl Planner<'_> {
    fn id(&self, kind: &str, key: &str) -> Uuid {
        Uuid::new_v5(
            &NS,
            format!("import:{}:{kind}:{key}", self.source).as_bytes(),
        )
    }

    fn of(&self, model: ModelKind) -> impl Iterator<Item = &Row> {
        self.rows.iter().filter(move |r| r.model == model)
    }

    /// A row of `model` whose `name` matches, ignoring case, among those `keep` accepts.
    fn named(&self, model: ModelKind, name: &str, keep: impl Fn(&Row) -> bool) -> Option<Uuid> {
        self.of(model)
            .find(|r| r.str("name").eq_ignore_ascii_case(name) && keep(r))
            .map(|r| r.id)
    }

    fn push(&mut self, actor: Uuid, what: &str, ops: Vec<Op>) {
        for chunk in ops.chunks(MAX_OPS_PER_TX) {
            self.plan.steps.push(Step {
                actor,
                what: what.into(),
                ops: chunk.to_vec(),
            });
        }
    }

    fn insert<E: model::Entity>(
        &mut self,
        ops: &mut Vec<Op>,
        what: &'static str,
        kind: ModelKind,
        row: E,
    ) {
        *self.plan.added.entry(what).or_default() += 1;
        ops.push(Op::Insert {
            model: kind,
            id: row.id(),
            fields: row.to_fields(),
        });
    }
}

/// What importing `bundle` into the workspace holding `rows` takes.
pub fn plan(rows: &[Row], importer: Uuid, bundle: &Bundle) -> Plan {
    let mut p = Planner {
        rows,
        importer,
        source: &bundle.source,
        existing: rows.iter().map(|r| r.id).collect(),
        plan: Plan::default(),
    };
    let mut base = vec![];

    // People: members matched by email, else members without an account.
    let mut people: HashMap<&str, Uuid> = HashMap::new();
    for person in &bundle.people {
        let email = person.email.as_deref().map(str::trim).unwrap_or("");
        let member = p
            .of(ModelKind::User)
            .find(|u| !email.is_empty() && u.str("email").eq_ignore_ascii_case(email));
        let id = match member {
            Some(u) => u.id,
            None => p.id("user", &person.id),
        };
        people.insert(&person.id, id);
        if p.existing.contains(&id) {
            p.plan.kept += 1;
            continue;
        }
        let user = User {
            id,
            name: name_of(&person.name),
            // No address of theirs: an invitation to it later makes a separate member.
            email: format!("{}@import.invalid", id.simple()),
            color: "#8b8fa3".into(),
            kind: USER_HUMAN,
            created_at: 0,
        };
        p.insert(&mut base, "people", ModelKind::User, user);
        let membership = Uuid::new_v5(&NS, format!("{id}/ws").as_bytes());
        base.push(Op::Insert {
            model: ModelKind::Membership,
            id: membership,
            fields: Membership {
                id: membership,
                user_id: id,
                team_id: None,
                role: ROLE_GUEST,
            }
            .to_fields(),
        });
    }

    // Teams and their statuses.
    let mut teams: HashMap<&str, Uuid> = HashMap::new();
    let mut states: HashMap<&str, Uuid> = HashMap::new();
    // The statuses of each team, for issues whose own status is unknown.
    let mut fallback: HashMap<Uuid, Uuid> = HashMap::new();
    let admins: Vec<Uuid> = p
        .of(ModelKind::Membership)
        .filter(|m| m.get("team_id") == Some(&Value::Null) && is_admin(m.int("role")))
        .filter_map(|m| m.id_field("user_id"))
        .collect();
    for team in &bundle.teams {
        let key = team.key.to_uppercase();
        let held = p
            .of(ModelKind::Team)
            .find(|t| t.str("key") == key)
            .map(|t| t.id);
        let id = held.unwrap_or_else(|| p.id("team", &team.key));
        teams.insert(&team.key, id);
        if held.is_some() {
            p.plan.kept += 1;
        } else {
            let row = model::Team {
                id,
                name: name_of(&team.name),
                key: key.clone(),
                created_at: 0,
            };
            p.insert(&mut base, "teams", ModelKind::Team, row);
            // Whoever runs the workspace sees the new team.
            for user in &admins {
                let mid = Uuid::new_v5(&NS, format!("{id}/member/{user}").as_bytes());
                base.push(Op::Insert {
                    model: ModelKind::Membership,
                    id: mid,
                    fields: Membership {
                        id: mid,
                        user_id: *user,
                        team_id: Some(id),
                        role: ROLE_MEMBER,
                    }
                    .to_fields(),
                });
            }
        }
        let mut position = p
            .of(ModelKind::WorkflowState)
            .filter(|s| s.id_field("team_id") == Some(id))
            .map(|s| s.str("position").to_string())
            .max();
        for state in &team.states {
            let same = |r: &Row| r.id_field("team_id") == Some(id);
            let named = p.named(ModelKind::WorkflowState, &state.name, same);
            let sid = named.unwrap_or_else(|| p.id("state", &state.id));
            states.insert(&state.id, sid);
            fallback.entry(id).or_insert(sid);
            if named.is_some() || p.existing.contains(&sid) {
                p.plan.kept += 1;
                continue;
            }
            let next = fracindex::between(position.as_deref(), None);
            position = Some(next.clone());
            let row = WorkflowState {
                id: sid,
                team_id: id,
                name: name_of(&state.name),
                kind: state.kind.clamp(STATE_BACKLOG, STATE_CANCELED),
                position: next,
                color: color(&state.color),
            };
            p.insert(&mut base, "statuses", ModelKind::WorkflowState, row);
        }
        if let Some(existing) = p
            .of(ModelKind::WorkflowState)
            .filter(|s| s.id_field("team_id") == Some(id))
            .min_by_key(|s| (s.int("kind") != STATE_TODO, s.str("position").to_string()))
        {
            fallback.insert(id, existing.id);
        }
    }

    let mut labels: HashMap<&str, (Uuid, Option<Uuid>)> = HashMap::new();
    for label in &bundle.labels {
        let team = label.team.as_deref().and_then(|k| teams.get(k).copied());
        let same = |r: &Row| {
            let theirs = r.id_field("team_id");
            theirs.is_none() || theirs == team
        };
        let named = p.named(ModelKind::Label, &label.name, same);
        let id = named.unwrap_or_else(|| p.id("label", &label.id));
        // A label already there may be the workspace's: it fits any team.
        let scope = match named {
            Some(n) => p
                .of(ModelKind::Label)
                .find(|r| r.id == n)
                .and_then(|r| r.id_field("team_id")),
            None => team,
        };
        labels.insert(&label.id, (id, scope));
        if named.is_some() || p.existing.contains(&id) {
            p.plan.kept += 1;
            continue;
        }
        let row = model::Label {
            id,
            team_id: team,
            name: name_of(&label.name),
            color: color(&label.color),
        };
        p.insert(&mut base, "labels", ModelKind::Label, row);
    }

    let mut projects: HashMap<&str, Uuid> = HashMap::new();
    for project in &bundle.projects {
        let named = p.named(ModelKind::Project, &project.name, |_| true);
        let id = named.unwrap_or_else(|| p.id("project", &project.id));
        projects.insert(&project.id, id);
        if named.is_some() || p.existing.contains(&id) {
            p.plan.kept += 1;
            continue;
        }
        let row = model::Project {
            id,
            name: name_of(&project.name),
            summary: cut(&project.summary, 500),
            state: project.state.clamp(0, 4),
            lead_id: project.lead.as_deref().and_then(|u| people.get(u).copied()),
            start_date: project.start.as_deref().and_then(parse_day),
            target_date: project.target.as_deref().and_then(parse_day),
            color: color(&project.color),
            archived_at: None,
        };
        p.insert(&mut base, "projects", ModelKind::Project, row);
    }
    let importer = p.importer;
    p.push(importer, "people, teams, labels and projects", base);
    if bundle.source.starts_with("github:") {
        let projects = bundle.projects.iter().map(|x| p.id("project", &x.id));
        let issues = bundle.issues.iter().map(|i| p.id("issue", &i.id));
        let comments = bundle.issues.iter().flat_map(|i| &i.comments);
        let comments = comments.map(|c| p.id("comment", &c.id));
        p.plan.outside = projects.chain(issues).chain(comments).collect();
    }

    // Issues in their source order, so that numbers keep it; parents are linked afterwards.
    let mut ordered: Vec<&source::Issue> = bundle.issues.iter().collect();
    ordered.sort_by(|a, b| (&a.team, a.number, &a.id).cmp(&(&b.team, b.number, &b.id)));
    let mut keys: HashMap<Uuid, String> = HashMap::new();
    let mut parents = vec![];
    let issue_ids: HashMap<&str, Uuid> = bundle
        .issues
        .iter()
        .map(|i| (i.id.as_str(), p.id("issue", &i.id)))
        .collect();
    let mut involved: HashSet<(Uuid, Uuid)> = HashSet::new();
    let mut writes = vec![];
    for issue in ordered {
        let Some(&team) = teams.get(issue.team.as_str()) else {
            let warning = format!("{}: its team is not in the source", issue.identifier);
            p.plan.warnings.push(warning);
            continue;
        };
        let state = issue.state.as_deref().and_then(|s| states.get(s).copied());
        let Some(state) = state.or_else(|| fallback.get(&team).copied()) else {
            let warning = format!("{}: its team has no status", issue.identifier);
            p.plan.warnings.push(warning);
            continue;
        };
        let person = |key: &Option<String>| key.as_deref().and_then(|u| people.get(u).copied());
        let creator = person(&issue.creator).unwrap_or(importer);
        let assignee = person(&issue.assignee);
        for user in [Some(creator), assignee].into_iter().flatten() {
            involved.insert((team, user));
        }
        let id = issue_ids[issue.id.as_str()];
        let created = parse_instant(&issue.created).unwrap_or(0);
        if p.existing.contains(&id) {
            p.plan.kept += 1;
        } else {
            let last = keys.get(&team).cloned().or_else(|| {
                p.of(ModelKind::Issue)
                    .filter(|r| r.id_field("team_id") == Some(team))
                    .map(|r| r.str("sort_key").to_string())
                    .max()
            });
            let sort_key = fracindex::between(last.as_deref(), None);
            keys.insert(team, sort_key.clone());
            let from = match issue.url.as_str() {
                "" => format!("*Imported from {}*", issue.identifier),
                url => format!("*Imported from [{}]({url})*", issue.identifier),
            };
            let body = match cut(&issue.body, MAX_TEXT).trim() {
                "" => from,
                text => format!("{text}\n\n{from}"),
            };
            let fits = |(label, scope): &(Uuid, Option<Uuid>)| {
                scope.is_none_or(|t| t == team).then_some(*label)
            };
            let row = model::Issue {
                id,
                team_id: team,
                number: 0,
                title: match issue.title.trim() {
                    "" => issue.identifier.clone(),
                    t => cut(t, MAX_TITLE),
                },
                description: LoroBytes(markdown::from_markdown(&body)),
                state_id: state,
                priority: issue.priority.clamp(0, 4),
                assignee_id: assignee,
                delegate_agent_id: None,
                label_ids: issue
                    .labels
                    .iter()
                    .filter_map(|l| labels.get(l.as_str()).and_then(fits))
                    .collect(),
                estimate: issue.estimate,
                due_date: issue.due.as_deref().and_then(parse_day),
                parent_id: None,
                project_id: issue
                    .project
                    .as_deref()
                    .and_then(|x| projects.get(x).copied()),
                cycle_id: None,
                sort_key,
                creator_id: creator,
                created_at: created,
                archived_at: issue.archived.as_deref().and_then(parse_instant),
            };
            let mut ops = vec![];
            p.insert(&mut ops, "issues", ModelKind::Issue, row);
            writes.push((creator, issue.identifier.clone(), ops));
            if let Some(&parent) = issue.parent.as_deref().and_then(|x| issue_ids.get(x)) {
                parents.push((id, parent));
            }
        }
        // Comments, oldest first so that a reply follows what it answers.
        let mut comments: Vec<&source::Comment> = issue.comments.iter().collect();
        comments.sort_by_key(|c| (parse_instant(&c.created), c.id.clone()));
        for comment in comments {
            let cid = p.id("comment", &comment.id);
            if p.existing.contains(&cid) {
                p.plan.kept += 1;
                continue;
            }
            let author = person(&comment.author).unwrap_or(importer);
            involved.insert((team, author));
            let row = model::Comment {
                id: cid,
                team_id: team,
                issue_id: id,
                author_id: author,
                body: LoroBytes(markdown::from_markdown(&cut(&comment.body, MAX_TEXT))),
                parent_id: comment.parent.as_deref().map(|c| p.id("comment", c)),
                created_at: parse_instant(&comment.created).unwrap_or(created),
            };
            let mut ops = vec![];
            p.insert(&mut ops, "comments", ModelKind::Comment, row);
            writes.push((author, issue.identifier.clone(), ops));
        }
    }
    // Authors and assignees belong to the teams they wrote in.
    let mut memberships = vec![];
    let mut involved: Vec<(Uuid, Uuid)> = involved.into_iter().collect();
    involved.sort();
    for (team, user) in involved {
        let id = Uuid::new_v5(&NS, format!("{team}/member/{user}").as_bytes());
        let already = p.existing.contains(&id) || admins.contains(&user) || user == importer;
        let new_person = bundle.people.iter().any(|x| p.id("user", &x.id) == user);
        if already || !new_person {
            continue;
        }
        memberships.push(Op::Insert {
            model: ModelKind::Membership,
            id,
            fields: Membership {
                id,
                user_id: user,
                team_id: Some(team),
                role: ROLE_MEMBER,
            }
            .to_fields(),
        });
    }
    p.push(importer, "team memberships", memberships);
    for (actor, what, ops) in writes {
        p.push(actor, &what, ops);
    }
    let links: Vec<Op> = parents
        .into_iter()
        .map(|(child, parent)| Op::Update {
            model: ModelKind::Issue,
            id: child,
            fields: Fields::from([("parent_id".to_string(), Value::Id(parent))]),
        })
        .collect();
    for op in links {
        p.push(importer, "sub-issues", vec![op]);
    }
    p.plan
}
