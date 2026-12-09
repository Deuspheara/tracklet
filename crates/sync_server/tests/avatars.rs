//! `UserAvatar` and `ProjectIcon` (TRK-270): a person picks their own companion (guests too, and
//! no admin picks for another), a project's icon is set by those who may edit the project, only
//! known characters, faces and icons are kept, the rows follow their person or project, and a
//! build from before them keeps syncing and is sent none. Scenarios run on both stores.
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
    member: Uuid,
    guest: Uuid,
    project: Uuid,
}

fn ack(m: ServerMsg) {
    assert!(matches!(m, ServerMsg::Ack { .. }), "{m:?}");
}

fn nack(m: ServerMsg) -> String {
    match m {
        ServerMsg::Nack { error, .. } => error,
        other => panic!("expected Nack, got {other:?}"),
    }
}

async fn setup(store: Arc<dyn Store>) -> Ctx {
    let e = Arc::new(Engine::new(
        store.clone(),
        Arc::new(MemoryBus::new()),
        Arc::new(ManualClock::default()),
    ));
    let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
    let (member, guest) = (Uuid::now_v7(), Uuid::now_v7());
    add_user(&e, &w, member, "Bot", ROLE_MEMBER, &[w.team]).await;
    add_user(&e, &w, guest, "Guest", ROLE_GUEST, &[w.team]).await;
    let project = Uuid::now_v7();
    let op = Op::Insert {
        model: ModelKind::Project,
        id: project,
        fields: Project {
            id: project,
            name: "Mobile".into(),
            summary: String::new(),
            state: 1,
            lead_id: None,
            start_date: None,
            target_date: None,
            color: "#5e6ad2".into(),
            archived_at: None,
        }
        .to_fields(),
    };
    ack(e
        .mutate(&user_ctx(w.ws, w.owner), tx(vec![op]))
        .await
        .unwrap());
    Ctx {
        e,
        store,
        w,
        member,
        guest,
        project,
    }
}

impl Ctx {
    async fn as_user(&self, user: Uuid, ops: Vec<Op>) -> ServerMsg {
        self.e
            .mutate(&user_ctx(self.w.ws, user), tx(ops))
            .await
            .unwrap()
    }

    fn avatar(&self, user: Uuid, character: &str, face: &str) -> Op {
        let id = user_avatar_id(user);
        Op::Insert {
            model: ModelKind::UserAvatar,
            id,
            fields: UserAvatar {
                id,
                user_id: user,
                character: character.into(),
                face: face.into(),
            }
            .to_fields(),
        }
    }

    fn icon(&self, project: Uuid, icon: &str) -> Op {
        let id = project_icon_id(project);
        Op::Insert {
            model: ModelKind::ProjectIcon,
            id,
            fields: ProjectIcon {
                id,
                project_id: project,
                icon: icon.into(),
            }
            .to_fields(),
        }
    }

    async fn row(&self, kind: ModelKind, id: Uuid) -> Option<Row> {
        self.store.get(self.w.ws, kind, id).await.unwrap()
    }
}

async fn a_person_picks_only_their_own(c: Ctx) {
    // Not in another's name, not even an admin's.
    nack(
        c.as_user(c.member, vec![c.avatar(c.w.owner, "cat", "wink")])
            .await,
    );
    nack(
        c.as_user(c.w.owner, vec![c.avatar(c.member, "cat", "wink")])
            .await,
    );
    // Not under an id of something else.
    let mut wrong = c.avatar(c.member, "cat", "wink");
    if let Op::Insert { id, .. } = &mut wrong {
        *id = Uuid::now_v7();
    }
    assert!(nack(c.as_user(c.member, vec![wrong]).await).contains("derive"));
    // A member, a guest and the owner each pick theirs.
    for (who, character) in [(c.member, "ghost"), (c.guest, "peach"), (c.w.owner, "cat")] {
        ack(c.as_user(who, vec![c.avatar(who, character, "owl")]).await);
    }
    let id = user_avatar_id(c.member);
    let said = c.row(ModelKind::UserAvatar, id).await.unwrap();
    assert_eq!(said.str("character"), "ghost");
    // A change of mind is an update; nobody else makes it, nor hands it over.
    let change = |character: &str| Op::Update {
        model: ModelKind::UserAvatar,
        id,
        fields: [("character".to_string(), Value::Str(character.into()))].into(),
    };
    ack(c.as_user(c.member, vec![change("robot")]).await);
    assert_eq!(
        c.row(ModelKind::UserAvatar, id)
            .await
            .unwrap()
            .str("character"),
        "robot"
    );
    nack(c.as_user(c.w.owner, vec![change("cat")]).await);
    let hand = Op::Update {
        model: ModelKind::UserAvatar,
        id,
        fields: [("user_id".to_string(), Value::Id(c.guest))].into(),
    };
    nack(c.as_user(c.member, vec![hand]).await);
    // Going back to the default is deleting the row, and only its person does.
    let gone = || Op::Delete {
        model: ModelKind::UserAvatar,
        id,
    };
    nack(c.as_user(c.w.owner, vec![gone()]).await);
    ack(c.as_user(c.member, vec![gone()]).await);
    assert!(c.row(ModelKind::UserAvatar, id).await.is_none());
}

async fn only_known_looks_are_kept(c: Ctx) {
    nack(
        c.as_user(c.member, vec![c.avatar(c.member, "dragon", "wink")])
            .await,
    );
    nack(
        c.as_user(c.member, vec![c.avatar(c.member, "cat", "grin")])
            .await,
    );
    nack(c.as_user(c.member, vec![c.avatar(c.member, "", "")]).await);
    for icon in PROJECT_ICONS {
        let id = project_icon_id(c.project);
        let op = c.icon(c.project, icon);
        ack(c.as_user(c.member, vec![op]).await);
        let op = Op::Update {
            model: ModelKind::ProjectIcon,
            id,
            fields: [("icon".to_string(), Value::Str("rocket".into()))].into(),
        };
        nack(c.as_user(c.member, vec![op]).await);
    }
    nack(
        c.as_user(c.member, vec![c.icon(Uuid::now_v7(), "star")])
            .await,
    );
}

async fn those_who_edit_the_project_set_its_icon(c: Ctx) {
    nack(c.as_user(c.guest, vec![c.icon(c.project, "bug")]).await);
    ack(c.as_user(c.member, vec![c.icon(c.project, "bug")]).await);
    // Made again, it is no clash and keeps what it says; a change is an update.
    ack(c.as_user(c.w.owner, vec![c.icon(c.project, "star")]).await);
    let id = project_icon_id(c.project);
    assert_eq!(
        c.row(ModelKind::ProjectIcon, id).await.unwrap().str("icon"),
        "bug"
    );
    let op = Op::Update {
        model: ModelKind::ProjectIcon,
        id,
        fields: [("icon".to_string(), Value::Str("star".into()))].into(),
    };
    ack(c.as_user(c.w.owner, vec![op]).await);
    assert_eq!(
        c.row(ModelKind::ProjectIcon, id).await.unwrap().str("icon"),
        "star"
    );
    // Not moved to another project, and gone with its project.
    let moved = Op::Update {
        model: ModelKind::ProjectIcon,
        id,
        fields: [("project_id".to_string(), Value::Id(Uuid::now_v7()))].into(),
    };
    nack(c.as_user(c.member, vec![moved]).await);
    let drop = Op::Delete {
        model: ModelKind::Project,
        id: c.project,
    };
    ack(c.as_user(c.w.owner, vec![drop]).await);
    assert!(c.row(ModelKind::ProjectIcon, id).await.is_none());
}

async fn a_person_who_leaves_takes_their_avatar(c: Ctx) {
    ack(c
        .as_user(c.guest, vec![c.avatar(c.guest, "blob", "smile")])
        .await);
    let gone = Op::Delete {
        model: ModelKind::User,
        id: c.guest,
    };
    // Erasing an account is the system's doing: nobody deletes a user through sync.
    ack(c
        .e
        .mutate(&system_ctx(c.w.ws, c.w.owner), tx(vec![gone]))
        .await
        .unwrap());
    assert!(
        c.row(ModelKind::UserAvatar, user_avatar_id(c.guest))
            .await
            .is_none()
    );
}

async fn an_older_build_keeps_syncing_and_is_sent_none_of_them(c: Ctx) {
    let start = c.store.last_sync_id(c.w.ws).await.unwrap();
    ack(c
        .as_user(c.member, vec![c.avatar(c.member, "cat", "wink")])
        .await);
    ack(c.as_user(c.member, vec![c.icon(c.project, "globe")]).await);
    let sent = |hash: u64| {
        let c = &c;
        async move {
            let hello = ClientMsg::Hello {
                protocol_version: PROTOCOL_VERSION,
                schema_hash: hash,
                last_sync_id: start,
                client_id: Uuid::now_v7(),
                token: String::new(),
            };
            let (_, out) = Session::hello(c.e.clone(), user_ctx(c.w.ws, c.w.owner), &hello)
                .await
                .expect("accepted");
            out.into_iter()
                .flat_map(|m| match m {
                    ServerMsg::Delta(p) => p.actions,
                    _ => vec![],
                })
                .map(|a| a.model)
                .collect::<Vec<_>>()
        }
    };
    let now = sent(SCHEMA_HASH).await;
    assert!(now.contains(&ModelKind::UserAvatar) && now.contains(&ModelKind::ProjectIcon));
    let first = ALL_METAS
        .iter()
        .position(|m| m.kind == ModelKind::UserAvatar)
        .expect("registered");
    let hash = compute_schema_hash(&ALL_METAS[..first]);
    assert!(
        !ClientSchema::of_hash(hash)
            .expect("still served")
            .knows(ModelKind::UserAvatar)
    );
    let old = sent(hash).await;
    assert!(!old.contains(&ModelKind::UserAvatar) && !old.contains(&ModelKind::ProjectIcon));
}

async fn all(store: impl Fn() -> Arc<dyn Store>) {
    a_person_picks_only_their_own(setup(store()).await).await;
    only_known_looks_are_kept(setup(store()).await).await;
    those_who_edit_the_project_set_its_icon(setup(store()).await).await;
    a_person_who_leaves_takes_their_avatar(setup(store()).await).await;
    an_older_build_keeps_syncing_and_is_sent_none_of_them(setup(store()).await).await;
}

#[test]
fn avatars_on_the_memory_store() {
    block_on(all(|| Arc::new(MemStore::new())));
}

#[sqlx::test(migrations = "../../migrations")]
async fn avatars_on_postgres(pool: PgPool) {
    let store = PgStore::new(pool);
    all(|| Arc::new(store.clone())).await;
}
