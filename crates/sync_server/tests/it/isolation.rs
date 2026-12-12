//! Team isolation: a client can neither place nor move rows into a visibility group it must not,
//! nor learn about another team's rows. Scenarios run on the memory and Postgres stores.
//!
//! Cast: `owner` (workspace owner) works in the secret team; `eve` is a member of her own team
//! only and knows the secret ids (a former teammate, a pasted link).
use bus::MemoryBus;
use futures::executor::block_on;
use model::*;
use protocol::*;
use sqlx::PgPool;
use std::sync::Arc;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

struct Ctx {
    e: Arc<Engine>,
    store: Arc<dyn Store>,
    w: World,
    eve: Uuid,
    /// Eve's team and one of its states.
    team_b: Uuid,
    state_b: Uuid,
    secret: Uuid,
    mine: Uuid,
}

async fn setup(store: Arc<dyn Store>) -> Ctx {
    let e = Arc::new(Engine::new(
        store.clone(),
        Arc::new(MemoryBus::new()),
        Arc::new(ManualClock::default()),
    ));
    let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
    let team_b = Uuid::now_v7();
    let r = e
        .mutate(
            &system_ctx(w.ws, w.owner),
            tx(default_team_ops(team_b, "Open", "OPN", 0, &[w.owner])),
        )
        .await
        .unwrap();
    ack(r);
    let eve = Uuid::now_v7();
    add_user(&e, &w, eve, "eve", ROLE_MEMBER, &[team_b]).await;
    let state_b = Uuid::new_v5(&NS, format!("{team_b}/state/1").as_bytes());
    let mut c = Ctx {
        e,
        store,
        w,
        eve,
        team_b,
        state_b,
        secret: Uuid::nil(),
        mine: Uuid::nil(),
    };
    c.secret = c.new_issue(c.w.owner, c.w.team, c.w.states[1]).await;
    c.mine = c.new_issue(eve, team_b, state_b).await;
    c
}

fn ack(m: ServerMsg) {
    assert!(matches!(m, ServerMsg::Ack { .. }), "expected Ack: {m:?}");
}

#[track_caller]
fn nack(m: ServerMsg) {
    assert!(matches!(m, ServerMsg::Nack { .. }), "expected Nack: {m:?}");
}

fn insert<E: Entity>(model: ModelKind, e: &E) -> Op {
    Op::Insert {
        model,
        id: e.id(),
        fields: e.to_fields(),
    }
}

fn update(model: ModelKind, id: Uuid, field: &str, value: Value) -> Op {
    let mut fields = Fields::new();
    fields.insert(field.into(), value);
    Op::Update { model, id, fields }
}

impl Ctx {
    async fn send(&self, user: Uuid, op: Op) -> ServerMsg {
        self.e
            .mutate(&user_ctx(self.w.ws, user), tx(vec![op]))
            .await
            .unwrap()
    }
    async fn new_issue(&self, actor: Uuid, team: Uuid, state: Uuid) -> Uuid {
        let id = Uuid::now_v7();
        let fields = new_issue_fields(team, state, actor, "issue", &fracindex::first());
        let op = Op::Insert {
            model: ModelKind::Issue,
            id,
            fields,
        };
        ack(self.send(actor, op).await);
        id
    }
    fn issue_op(&self, actor: Uuid, f: impl FnOnce(&mut Fields)) -> Op {
        let id = Uuid::now_v7();
        let mut fields =
            new_issue_fields(self.team_b, self.state_b, actor, "x", &fracindex::first());
        f(&mut fields);
        Op::Insert {
            model: ModelKind::Issue,
            id,
            fields,
        }
    }
    fn comment(&self, author: Uuid, team: Uuid, issue: Uuid, parent: Option<Uuid>) -> Comment {
        Comment {
            id: Uuid::now_v7(),
            team_id: team,
            issue_id: issue,
            author_id: author,
            body: LoroBytes(richtext::from_plain("hi")),
            parent_id: parent,
            created_at: 0,
        }
    }
    fn relation(&self, team: Uuid, issue: Uuid, other: Uuid) -> IssueRelation {
        IssueRelation {
            id: Uuid::now_v7(),
            team_id: team,
            issue_id: issue,
            related_issue_id: other,
            kind: 1,
        }
    }
    async fn row(&self, model: ModelKind, id: Uuid) -> Option<Row> {
        self.store.get(self.w.ws, model, id).await.unwrap()
    }
    async fn notifications(&self, user: Uuid) -> Vec<Row> {
        self.store
            .by_index(self.w.ws, ModelKind::Notification, "user_id", user)
            .await
            .unwrap()
    }
}

/// A child's team is its issue's team: a mismatch would show it to the wrong people.
async fn child_team_scenario(c: Ctx) {
    // Eve plants rows on the secret issue, labelled with her own team; the owner mislabels too.
    for actor in [c.eve, c.w.owner] {
        let cm = c.comment(actor, c.team_b, c.secret, None);
        nack(c.send(actor, insert(ModelKind::Comment, &cm)).await);
        let file = Attachment {
            id: Uuid::now_v7(),
            team_id: c.team_b,
            issue_id: c.secret,
            filename: "a.txt".into(),
            size: 1,
            content_type: "text/plain".into(),
            s3_key: String::new(),
            creator_id: actor,
            created_at: 0,
        };
        nack(c.send(actor, insert(ModelKind::Attachment, &file)).await);
        let rel = c.relation(c.team_b, c.secret, c.mine);
        nack(c.send(actor, insert(ModelKind::IssueRelation, &rel)).await);
        let link = IssueMilestone {
            id: issue_milestone_id(c.secret),
            team_id: c.team_b,
            issue_id: c.secret,
            milestone_id: None,
        };
        nack(
            c.send(actor, insert(ModelKind::IssueMilestone, &link))
                .await,
        );
    }
    // A row cannot be moved to another issue afterwards.
    let cm = c.comment(c.eve, c.team_b, c.mine, None);
    ack(c.send(c.eve, insert(ModelKind::Comment, &cm)).await);
    let link = IssueMilestone {
        id: issue_milestone_id(c.mine),
        team_id: c.team_b,
        issue_id: c.mine,
        milestone_id: None,
    };
    ack(c
        .send(c.eve, insert(ModelKind::IssueMilestone, &link))
        .await);
    let rel = c.relation(c.team_b, c.mine, c.mine);
    ack(c.send(c.eve, insert(ModelKind::IssueRelation, &rel)).await);
    for (model, id) in [
        (ModelKind::Comment, cm.id),
        (ModelKind::IssueMilestone, link.id),
        (ModelKind::IssueRelation, rel.id),
    ] {
        let to = update(model, id, "issue_id", Value::Id(c.secret));
        nack(c.send(c.eve, to).await);
        let team = update(model, id, "team_id", Value::Id(c.w.team));
        nack(c.send(c.eve, team).await);
    }
    // A reply stays on its parent's issue, on insert and on update.
    let secret = c.comment(c.w.owner, c.w.team, c.secret, None);
    ack(c.send(c.w.owner, insert(ModelKind::Comment, &secret)).await);
    let reply = c.comment(c.eve, c.team_b, c.mine, Some(secret.id));
    nack(c.send(c.eve, insert(ModelKind::Comment, &reply)).await);
    let adopt = update(ModelKind::Comment, cm.id, "parent_id", Value::Id(secret.id));
    nack(c.send(c.eve, adopt).await);
}

/// Sub-issues and relations may cross teams, but only between issues the writer can read.
async fn hidden_issue_link_scenario(c: Ctx) {
    let secret = Value::Id(c.secret);
    let sub = c.issue_op(c.eve, |f| {
        f.insert("parent_id".into(), secret.clone());
    });
    nack(c.send(c.eve, sub).await);
    let adopt = update(ModelKind::Issue, c.mine, "parent_id", secret.clone());
    nack(c.send(c.eve, adopt).await);
    let rel = c.relation(c.team_b, c.mine, c.secret);
    nack(c.send(c.eve, insert(ModelKind::IssueRelation, &rel)).await);
    let rel = c.relation(c.team_b, c.mine, c.mine);
    ack(c.send(c.eve, insert(ModelKind::IssueRelation, &rel)).await);
    let retarget = update(
        ModelKind::IssueRelation,
        rel.id,
        "related_issue_id",
        secret.clone(),
    );
    nack(c.send(c.eve, retarget).await);
    // The owner is in both teams, and a link already there does not block later edits.
    let link = update(ModelKind::Issue, c.mine, "parent_id", secret.clone());
    ack(c.send(c.w.owner, link).await);
    let title = update(ModelKind::Issue, c.mine, "title", Value::Str("t".into()));
    ack(c.send(c.eve, title).await);
}

/// Team labels, states and cycles stay in their team.
async fn team_scoped_field_scenario(c: Ctx) {
    let label = Label {
        id: Uuid::now_v7(),
        team_id: Some(c.w.team),
        name: "secret".into(),
        color: "#fff".into(),
    };
    ack(c.send(c.w.owner, insert(ModelKind::Label, &label)).await);
    let cycle = Cycle {
        id: Uuid::now_v7(),
        team_id: c.w.team,
        number: 0,
        name: "secret".into(),
        starts_at: 0,
        ends_at: 1,
    };
    ack(c.send(c.w.owner, insert(ModelKind::Cycle, &cycle)).await);
    for (field, value) in [
        ("label_ids", Value::Ids(vec![label.id])),
        ("cycle_id", Value::Id(cycle.id)),
        ("state_id", Value::Id(c.w.states[2])),
    ] {
        let op = update(ModelKind::Issue, c.mine, field, value.clone());
        nack(c.send(c.eve, op).await);
        let new = c.issue_op(c.eve, |f| {
            f.insert(field.into(), value);
        });
        nack(c.send(c.eve, new).await);
    }
}

/// Notifications only reach people who can read the issue, and stay the recipient's own.
async fn notification_scenario(c: Ctx) {
    // Assigning or discussing a secret issue says nothing to an outsider.
    let assign = update(ModelKind::Issue, c.secret, "assignee_id", Value::Id(c.eve));
    ack(c.send(c.w.owner, assign).await);
    let mut doc = richtext::RichDoc::from_snapshot(&richtext::from_plain("@eve look"));
    doc.mention(
        0..4,
        richtext::Mention {
            kind: richtext::MentionKind::User,
            id: c.eve,
        },
    );
    let mut cm = c.comment(c.w.owner, c.w.team, c.secret, None);
    cm.body = LoroBytes(doc.snapshot());
    ack(c.send(c.w.owner, insert(ModelKind::Comment, &cm)).await);
    assert!(c.notifications(c.eve).await.is_empty(), "leaked");

    // Eve's own notification (on her issue) can only be marked read.
    let assign = update(ModelKind::Issue, c.mine, "assignee_id", Value::Id(c.eve));
    ack(c.send(c.w.owner, assign).await);
    let n = c.notifications(c.eve).await.remove(0);
    let repoint = update(
        ModelKind::Notification,
        n.id,
        "issue_id",
        Value::Id(c.secret),
    );
    nack(c.send(c.eve, repoint).await);
    let read = update(ModelKind::Notification, n.id, "read_at", Value::Int(1));
    ack(c.send(c.eve, read).await);

    // Triage state: only for one's own notification, under its derived id, never handed over.
    let state = |user: Uuid, id: Uuid| NotificationState {
        id,
        user_id: user,
        notification_id: n.id,
        snoozed_until: None,
        archived_at: Some(1),
    };
    let squat = state(c.w.owner, notification_state_id(n.id));
    nack(
        c.send(c.w.owner, insert(ModelKind::NotificationState, &squat))
            .await,
    );
    let odd = state(c.eve, Uuid::now_v7());
    nack(
        c.send(c.eve, insert(ModelKind::NotificationState, &odd))
            .await,
    );
    let own = state(c.eve, notification_state_id(n.id));
    ack(c
        .send(c.eve, insert(ModelKind::NotificationState, &own))
        .await);
    let give = update(
        ModelKind::NotificationState,
        own.id,
        "user_id",
        Value::Id(c.w.owner),
    );
    nack(c.send(c.w.owner, give.clone()).await);
    nack(c.send(c.eve, give).await);
}

/// Private views are personal, even for admins; unsharing does not publish the new values.
async fn view_scenario(c: Ctx) {
    let view = |owner: Uuid, shared: bool| View {
        id: Uuid::now_v7(),
        owner_id: owner,
        team_id: None,
        name: "v".into(),
        filter: String::new(),
        shared,
    };
    let planted = view(c.eve, false);
    nack(c.send(c.w.owner, insert(ModelKind::View, &planted)).await);
    let private = view(c.eve, false);
    ack(c.send(c.eve, insert(ModelKind::View, &private)).await);
    let publish = update(ModelKind::View, private.id, "shared", Value::Bool(true));
    nack(c.send(c.w.owner, publish.clone()).await);
    let hand = update(
        ModelKind::View,
        private.id,
        "owner_id",
        Value::Id(c.w.owner),
    );
    nack(c.send(c.eve, hand).await);

    // Sharing delivers the whole row to the workspace; unsharing only removes it there.
    let head = c.store.last_sync_id(c.w.ws).await.unwrap();
    ack(c.send(c.eve, publish).await);
    let mut fields = Fields::new();
    fields.insert("shared".into(), Value::Bool(false));
    fields.insert("filter".into(), Value::Str("secret filter".into()));
    let hide = Op::Update {
        model: ModelKind::View,
        id: private.id,
        fields,
    };
    ack(c.send(c.eve, hide).await);
    let log = c.store.actions(c.w.ws, head, i64::MAX, 100).await.unwrap();
    let workspace: Vec<_> = log.iter().filter(|a| a.groups.contains(&c.w.ws)).collect();
    assert!(
        workspace
            .iter()
            .any(|a| a.action == Action::Insert && a.data.contains_key("name")),
        "{workspace:?}"
    );
    assert!(
        workspace
            .iter()
            .all(|a| !format!("{:?}", a.data).contains("secret filter")),
        "{workspace:?}"
    );
    assert_eq!(
        c.row(ModelKind::View, private.id).await.unwrap().groups,
        vec![c.eve]
    );
}

/// Presence about a hidden issue neither reaches nor comes from an outsider.
async fn presence_scenario(c: Ctx) {
    let hello = ClientMsg::Hello {
        protocol_version: PROTOCOL_VERSION,
        schema_hash: SCHEMA_HASH,
        last_sync_id: c.store.last_sync_id(c.w.ws).await.unwrap(),
        client_id: Uuid::now_v7(),
        token: String::new(),
    };
    let (mut s, _) = Session::hello(c.e.clone(), user_ctx(c.w.ws, c.eve), &hello)
        .await
        .expect("session");
    let on = |issue_id| Presence {
        user_id: c.w.owner,
        issue_id,
        typing: true,
        cursor: None,
    };
    assert!(!s.may_see_presence(&on(Some(c.secret))).await);
    assert!(!s.may_see_presence(&on(Some(Uuid::now_v7()))).await);
    assert!(s.may_see_presence(&on(Some(c.mine))).await);
    assert!(s.may_see_presence(&on(None)).await);
}

/// A group is named by an id, and accounts, roles and the workspace are named in the same space
/// as teams: a team that took one of their ids would hand its members those private rows.
async fn team_id_scenario(c: Ctx) {
    let admin = Uuid::now_v7();
    add_user(&c.e, &c.w, admin, "mallory", ROLE_ADMIN, &[]).await;
    let team = |id: Uuid, key: &str| default_team_ops(id, "Mine", key, 0, &[]).remove(0);
    for (i, id) in [c.w.owner, c.eve, c.w.ws, role_group(c.w.ws, ROLE_ADMIN)]
        .into_iter()
        .enumerate()
    {
        nack(c.send(admin, team(id, &format!("T{i}"))).await);
    }
    // The other way round: an account made later cannot step into a team's group.
    let later = Uuid::now_v7();
    ack(c.send(admin, team(later, "LAT")).await);
    let joins =
        c.e.mutate(
            &system_ctx(c.w.ws, c.w.owner),
            tx(user_ops(later, "late", USER_HUMAN, ROLE_MEMBER, &[])),
        )
        .await
        .unwrap();
    nack(joins);
}

/// Where an account's mail goes and what kind of account it is come from the server, never
/// from a client: not even from an admin.
async fn account_field_scenario(c: Ctx) {
    let admin = Uuid::now_v7();
    add_user(&c.e, &c.w, admin, "mallory", ROLE_ADMIN, &[]).await;
    let set = |field: &str, value: Value| update(ModelKind::User, c.eve, field, value);
    for who in [c.eve, admin] {
        nack(
            c.send(who, set("email", Value::Str("mallory@example.net".into())))
                .await,
        );
        nack(c.send(who, set("kind", Value::Int(USER_AGENT))).await);
    }
    // Writing back what is there changes nothing, and a name is theirs to choose.
    ack(c
        .send(c.eve, set("email", Value::Str("eve@example.com".into())))
        .await);
    ack(c.send(c.eve, set("name", Value::Str("Eve".into()))).await);
    // Members come by invitation, not as rows a client makes up.
    let made_up = user_ops(Uuid::now_v7(), "ghost", USER_HUMAN, ROLE_MEMBER, &[]).remove(0);
    nack(c.send(admin, made_up).await);
    let erased =
        c.e.mutate(
            &system_ctx(c.w.ws, c.w.owner),
            tx(vec![set("email", Value::Str(String::new()))]),
        )
        .await
        .unwrap();
    ack(erased);
}

/// Naming a team's rows answers the same whether they exist or not, and no two teams share a key.
async fn hidden_row_scenario(c: Ctx) {
    let why = |m: ServerMsg| match m {
        ServerMsg::Nack { error, .. } => error,
        other => panic!("expected Nack: {other:?}"),
    };
    for (field, hidden) in [("state_id", c.w.states[2]), ("label_ids", Uuid::now_v7())] {
        if field == "label_ids" {
            let label = Label {
                id: hidden,
                team_id: Some(c.w.team),
                name: "secret".into(),
                color: "#fff".into(),
            };
            ack(c.send(c.w.owner, insert(ModelKind::Label, &label)).await);
        }
        let mut answers = vec![];
        for id in [hidden, Uuid::now_v7()] {
            let value = if field == "label_ids" {
                Value::Ids(vec![id])
            } else {
                Value::Id(id)
            };
            let op = update(ModelKind::Issue, c.mine, field, value);
            answers.push(why(c.send(c.eve, op).await));
        }
        assert_eq!(answers[0], answers[1], "{field}");
    }
    let team = |key: &str| default_team_ops(Uuid::now_v7(), "Again", key, 0, &[]).remove(0);
    for key in ["OPN", "opn"] {
        let taken = c.send(c.w.owner, team(key)).await;
        assert_eq!(why(taken), "that key is already used");
    }
    ack(c.send(c.w.owner, team("NEW")).await);
    let onto = update(ModelKind::Team, c.team_b, "key", Value::Str("NEW".into()));
    assert_eq!(
        why(c.send(c.w.owner, onto).await),
        "that key is already used"
    );
    let recased = update(ModelKind::Team, c.team_b, "key", Value::Str("Opn".into()));
    ack(c.send(c.w.owner, recased).await);
}

macro_rules! on_both_stores {
    ($($mem:ident, $pg:ident => $run:ident;)*) => {$(
        #[test]
        fn $mem() {
            block_on(async { $run(setup(Arc::new(MemStore::new())).await).await });
        }
        #[sqlx::test(migrations = "../../migrations")]
        async fn $pg(pool: PgPool) {
            $run(setup(Arc::new(PgStore::new(pool))).await).await;
        }
    )*};
}

/// A file's name is where apps save it: the engine refuses a path, new or renamed.
async fn attachment_name_scenario(c: Ctx) {
    let mut file = Attachment {
        id: Uuid::now_v7(),
        team_id: c.team_b,
        issue_id: c.mine,
        filename: "../../.zshrc".into(),
        size: 1,
        content_type: "text/plain".into(),
        s3_key: String::new(),
        creator_id: c.eve,
        created_at: 0,
    };
    nack(c.send(c.eve, insert(ModelKind::Attachment, &file)).await);
    assert!(c.row(ModelKind::Attachment, file.id).await.is_none());

    file.filename = "notes.txt".into();
    ack(c.send(c.eve, insert(ModelKind::Attachment, &file)).await);
    for bad in ["../x", "a\\b", ".hidden", "a\nb"] {
        let rename = update(
            ModelKind::Attachment,
            file.id,
            "filename",
            Value::Str(bad.into()),
        );
        nack(c.send(c.eve, rename).await);
    }
    let row = c.row(ModelKind::Attachment, file.id).await.unwrap();
    assert_eq!(row.str("filename"), "notes.txt");
}

on_both_stores! {
    attachment_name_memory, attachment_name_postgres => attachment_name_scenario;
    child_team_memory, child_team_postgres => child_team_scenario;
    hidden_links_memory, hidden_links_postgres => hidden_issue_link_scenario;
    team_fields_memory, team_fields_postgres => team_scoped_field_scenario;
    notifications_memory, notifications_postgres => notification_scenario;
    views_memory, views_postgres => view_scenario;
    presence_memory, presence_postgres => presence_scenario;
    team_ids_memory, team_ids_postgres => team_id_scenario;
    account_fields_memory, account_fields_postgres => account_field_scenario;
    hidden_rows_memory, hidden_rows_postgres => hidden_row_scenario;
}
