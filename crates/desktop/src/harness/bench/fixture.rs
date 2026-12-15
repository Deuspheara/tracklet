//! Synthetic workspaces for the bench: a plain 10k-issue one for the list scroll, and a `rich`
//! one (assignees, priorities, comments, history, notifications) for every other scenario.
use model::Entity as _;
use model::*;
use store_sqlite::SqliteStore;
use sync_client::runtime::{RuntimeConfig, SyncHandle};
use uuid::Uuid;

pub const WORKSPACE: Uuid = Uuid::from_u128(1);
pub const TEAM: Uuid = Uuid::from_u128(2);
pub const ME: Uuid = Uuid::from_u128(3);
/// Assignees of the rich workspace; the first is `ME`.
const PEOPLE: usize = 8;
const NOTIFICATIONS: usize = 3_000;
const COMMENTS: usize = 10_000;
const HISTORY: usize = 20_000;
const HOUR: i64 = 3_600_000;
const NOW: i64 = 1_750_075_200_000;

/// Live handles of a synthetic workspace.
pub struct Fixture {
    pub sync: SyncHandle,
    pub me: Uuid,
    pub _store: SqliteStore,
    pub _rt: tokio::runtime::Runtime,
}

/// The id of issue number `i + 1`.
pub fn issue_id(i: usize) -> Uuid {
    Uuid::from_u128(1000 + i as u128)
}

pub fn config() -> RuntimeConfig {
    RuntimeConfig {
        base_url: "http://127.0.0.1:1".into(),
        token: "x".into(),
        workspace_id: WORKSPACE,
        user_id: ME,
        client_id: Uuid::now_v7(),
        immediate: false,
        codec: protocol::Codec::default(),
    }
}

/// A fresh, empty local database in a temporary folder.
pub fn temp_store() -> (std::path::PathBuf, SqliteStore) {
    let dir = std::env::temp_dir().join(format!("tracklet-bench-{}", Uuid::now_v7()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("db.sqlite");
    let store = SqliteStore::open(&path, WORKSPACE).unwrap();
    (path, store)
}

/// Build a synthetic workspace holding `rows`.
pub fn fixture(rows: Vec<Row>) -> (Fixture, store_sqlite::SqliteHandle) {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let sync = rt.block_on(SyncHandle::start(config(), None));
    sync.with_core(|c| c.install_bootstrap(10, vec![WORKSPACE, TEAM, ME], rows));
    let (_, store) = temp_store();
    let handle = store.handle();
    (
        Fixture {
            sync,
            me: ME,
            _store: store,
            _rt: rt,
        },
        handle,
    )
}

fn row(model: ModelKind, id: Uuid, fields: Fields, group: Uuid) -> Row {
    let mut r = Row::new(model, id, fields);
    r.groups = vec![group];
    r
}

fn person(i: usize) -> Uuid {
    match i % PEOPLE {
        0 => ME,
        n => Uuid::from_u128(10 + n as u128),
    }
}

/// The rows of a workspace with `n` issues; `rich` adds what the other screens show.
pub fn rows(n: usize, rich: bool) -> Vec<Row> {
    let (ws, team, me) = (WORKSPACE, TEAM, ME);
    let mut rows = vec![];
    rows.push(row(
        ModelKind::Workspace,
        ws,
        Workspace {
            id: ws,
            name: "Test".into(),
            slug: "t".into(),
            created_at: 0,
        }
        .to_fields(),
        ws,
    ));
    rows.push(row(
        ModelKind::Team,
        team,
        Team {
            id: team,
            name: "Eng".into(),
            key: "ENG".into(),
            created_at: 0,
        }
        .to_fields(),
        team,
    ));
    for i in 0..if rich { PEOPLE } else { 1 } {
        let id = person(i);
        let user = User {
            id,
            name: if i == 0 {
                "Ada".into()
            } else {
                format!("Person {i}")
            },
            email: format!("p{i}@x.com"),
            color: "#fff".into(),
            kind: 0,
            created_at: 0,
        };
        rows.push(row(ModelKind::User, id, user.to_fields(), ws));
    }
    let keys = fracindex::spread(5);
    let mut states = vec![];
    for (i, (name, kind)) in [
        ("Backlog", 0),
        ("Todo", 1),
        ("In Progress", 2),
        ("Done", 3),
        ("Canceled", 4),
    ]
    .iter()
    .enumerate()
    {
        let id = Uuid::from_u128(100 + i as u128);
        states.push(id);
        let state = WorkflowState {
            id,
            team_id: team,
            name: (*name).into(),
            kind: *kind,
            position: keys[i].clone(),
            color: "#8d969a".into(),
        };
        rows.push(row(ModelKind::WorkflowState, id, state.to_fields(), team));
    }
    for (i, key) in fracindex::spread(n).into_iter().enumerate() {
        let id = issue_id(i);
        let issue = Issue {
            id,
            team_id: team,
            number: i as i64 + 1,
            title: format!("Issue {i}: synthetic benchmark title for row {i}"),
            description: if rich {
                LoroBytes(richtext::from_plain(&format!(
                    "Steps for issue {i}: open the app, edit, reconnect."
                )))
            } else {
                LoroBytes::default()
            },
            state_id: states[if rich { i % 5 } else { 1 }],
            priority: if rich { (i % 5) as i64 } else { 0 },
            assignee_id: rich.then(|| person(i / 5)),
            delegate_agent_id: None,
            label_ids: vec![],
            estimate: None,
            due_date: None,
            parent_id: None,
            project_id: None,
            cycle_id: None,
            sort_key: key,
            creator_id: if rich { person(i / 3) } else { me },
            created_at: if rich { NOW - i as i64 * HOUR } else { 0 },
            archived_at: None,
        };
        rows.push(row(ModelKind::Issue, id, issue.to_fields(), team));
    }
    if !rich {
        return rows;
    }
    for i in 0..COMMENTS {
        let id = Uuid::from_u128(1_000_000 + i as u128);
        let comment = Comment {
            id,
            team_id: team,
            issue_id: issue_id((i * 7) % n),
            author_id: person(i),
            body: LoroBytes(richtext::from_plain(
                "Looks right to me, merging after the checks.",
            )),
            parent_id: None,
            created_at: NOW - i as i64 * HOUR / 4,
        };
        rows.push(row(ModelKind::Comment, id, comment.to_fields(), team));
    }
    for i in 0..HISTORY {
        let id = Uuid::from_u128(2_000_000 + i as u128);
        let (from, to) = (states[i % 5], states[(i + 1) % 5]);
        let mut fields = Fields::default();
        for (name, value) in [
            ("team_id", Value::Id(team)),
            ("issue_id", Value::Id(issue_id((i * 11) % n))),
            ("actor_id", Value::Id(person(i))),
            ("field", Value::Str("state_id".into())),
            ("from_value", Value::Str(from.to_string())),
            ("to_value", Value::Str(to.to_string())),
            ("created_at", Value::Int(NOW - i as i64 * HOUR / 8)),
        ] {
            fields.insert(name.into(), value);
        }
        rows.push(row(ModelKind::IssueHistory, id, fields, team));
    }
    for i in 0..NOTIFICATIONS {
        let id = Uuid::from_u128(3_000_000 + i as u128);
        let notification = Notification {
            id,
            user_id: me,
            kind: (i % 3) as i64,
            issue_id: Some(issue_id((i * 7) % n)),
            actor_id: person(1 + i % (PEOPLE - 1)),
            read_at: (i % 4 == 0).then_some(NOW),
            created_at: NOW - i as i64 * HOUR / 6,
        };
        rows.push(row(
            ModelKind::Notification,
            id,
            notification.to_fields(),
            me,
        ));
    }
    rows
}
