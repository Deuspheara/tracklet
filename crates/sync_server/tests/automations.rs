//! Automatic closing and archiving: what is due, what is left alone, and how it is recorded.
use bus::MemoryBus;
use futures::executor::block_on;
use model::*;
use protocol::*;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

const DAY: i64 = 86_400_000;
const BACKLOG: usize = 0;
const TODO: usize = 1;
const DONE: usize = 3;
const CANCELED: usize = 4;

struct Ctx {
    e: Engine,
    store: MemStore,
    clock: Arc<ManualClock>,
    w: World,
}

impl Ctx {
    /// A team that closes after 30 quiet days and archives after 60, 100 days in.
    async fn new() -> Ctx {
        let store = MemStore::new();
        let clock = Arc::new(ManualClock((100 * DAY).into()));
        let e = Engine::new(
            Arc::new(store.clone()),
            Arc::new(MemoryBus::new()),
            clock.clone(),
        );
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        let c = Ctx { e, store, clock, w };
        c.rule(30, 60).await;
        c
    }

    async fn run(&self, op: Op) {
        let r = self
            .e
            .mutate(&user_ctx(self.w.ws, self.w.owner), tx(vec![op]))
            .await
            .unwrap();
        assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
    }

    async fn insert<E: Entity>(&self, model: ModelKind, row: E) {
        self.run(Op::Insert {
            model,
            id: row.id(),
            fields: row.to_fields(),
        })
        .await;
    }

    async fn rule(&self, close_after_days: i64, archive_after_days: i64) {
        let id = team_automation_id(self.w.team);
        let row = TeamAutomation {
            id,
            team_id: self.w.team,
            close_after_days,
            archive_after_days,
        };
        self.insert(ModelKind::TeamAutomation, row).await;
    }

    /// An issue in status `state`, made at day 0, with `extra` fields.
    async fn issue(&self, state: usize, extra: &[(&str, Value)]) -> Uuid {
        let id = Uuid::now_v7();
        let mut fields =
            new_issue_fields(self.w.team, self.w.states[state], self.w.owner, "x", "a0");
        for (k, v) in extra {
            fields.insert((*k).into(), v.clone());
        }
        self.run(Op::Insert {
            model: ModelKind::Issue,
            id,
            fields,
        })
        .await;
        id
    }

    async fn get(&self, id: Uuid) -> Row {
        let row = self.store.get(self.w.ws, ModelKind::Issue, id).await;
        row.unwrap().expect("issue")
    }

    async fn status(&self, id: Uuid) -> usize {
        let state = self.get(id).await.id_field("state_id").unwrap();
        self.w.states.iter().position(|s| *s == state).unwrap()
    }

    async fn archived(&self, id: Uuid) -> bool {
        !self.get(id).await.fields["archived_at"].is_null()
    }

    async fn automate(&self) -> AutomationReport {
        self.e.run_automations(self.w.ws).await.unwrap()
    }
}

#[test]
fn quiet_open_issues_close_and_quiet_finished_ones_are_archived() {
    block_on(async {
        let c = Ctx::new().await;
        let bob = Uuid::now_v7();
        add_user(&c.e, &c.w, bob, "bob", ROLE_MEMBER, &[c.w.team]).await;
        let stale = c.issue(BACKLOG, &[("assignee_id", Value::Id(bob))]).await;
        let finished = c.issue(DONE, &[]).await;
        let fresh = c.issue(TODO, &[("created_at", Value::Int(90 * DAY))]).await;
        let touched = c.issue(TODO, &[]).await;
        c.run(Op::Update {
            model: ModelKind::Issue,
            id: touched,
            fields: Fields::from([("priority".to_string(), Value::Int(1))]),
        })
        .await;
        let last = c.store.last_sync_id(c.w.ws).await.unwrap();
        let done = c.automate().await;
        assert_eq!((done.closed, done.archived), (1, 1));
        assert_eq!(c.status(stale).await, CANCELED);
        assert!(c.archived(finished).await);
        assert_eq!(c.status(fresh).await, TODO);
        assert_eq!(c.status(touched).await, TODO, "changed recently");
        let actions = c.store.actions(c.w.ws, last, i64::MAX, 100).await.unwrap();
        let actor = automation_actor_id(c.w.ws);
        assert!(actions.iter().all(|a| a.actor_id == actor));
        for model in [ModelKind::IssueHistory, ModelKind::Notification] {
            assert!(actions.iter().any(|a| a.model == model), "{model:?}");
        }
        assert_eq!(c.automate().await, AutomationReport::default(), "once");
        // What was closed is archived once it has been quiet long enough.
        c.clock.0.fetch_add(61 * DAY, Ordering::SeqCst);
        c.automate().await;
        assert!(c.archived(stale).await);
    });
}

#[test]
fn running_cycles_unfinished_projects_and_open_family_are_left_alone() {
    block_on(async {
        let c = Ctx::new().await;
        let cycle = Uuid::now_v7();
        c.insert(
            ModelKind::Cycle,
            Cycle {
                id: cycle,
                team_id: c.w.team,
                number: 0,
                name: "now".into(),
                starts_at: 95,
                ends_at: 110,
            },
        )
        .await;
        let project = Uuid::now_v7();
        c.insert(
            ModelKind::Project,
            Project {
                id: project,
                name: "p".into(),
                summary: String::new(),
                state: 1,
                lead_id: None,
                start_date: None,
                target_date: None,
                color: "#000000".into(),
                archived_at: None,
            },
        )
        .await;
        let in_cycle = c.issue(DONE, &[("cycle_id", Value::Id(cycle))]).await;
        let in_project = c.issue(TODO, &[("project_id", Value::Id(project))]).await;
        let parent = c.issue(DONE, &[]).await;
        let child = c
            .issue(
                TODO,
                &[
                    ("parent_id", Value::Id(parent)),
                    ("created_at", Value::Int(99 * DAY)),
                ],
            )
            .await;
        let open_parent = c.issue(TODO, &[("created_at", Value::Int(99 * DAY))]).await;
        let finished_child = c
            .issue(DONE, &[("parent_id", Value::Id(open_parent))])
            .await;
        assert_eq!(c.automate().await, AutomationReport::default());
        for id in [in_cycle, parent, finished_child] {
            assert!(!c.archived(id).await);
        }
        assert_eq!(c.status(in_project).await, TODO);
        assert_eq!(c.status(child).await, TODO);
    });
}

#[test]
fn only_admins_set_the_rule() {
    block_on(async {
        let c = Ctx::new().await;
        let bob = Uuid::now_v7();
        add_user(&c.e, &c.w, bob, "bob", ROLE_MEMBER, &[c.w.team]).await;
        let op = Op::Update {
            model: ModelKind::TeamAutomation,
            id: team_automation_id(c.w.team),
            fields: Fields::from([("close_after_days".to_string(), Value::Int(1))]),
        };
        let r =
            c.e.mutate(&user_ctx(c.w.ws, bob), tx(vec![op]))
                .await
                .unwrap();
        assert!(matches!(r, ServerMsg::Nack { .. }), "{r:?}");
    });
}

#[test]
fn a_deleted_issue_can_come_back_for_thirty_days_of_the_servers_clock() {
    block_on(async {
        let c = Ctx::new().await;
        let issue = c.issue(TODO, &[("created_at", Value::Int(99 * DAY))]).await;
        c.run(Op::Archive {
            model: ModelKind::Issue,
            id: issue,
        })
        .await;
        let mark = issue_trash_id(issue);
        let row = IssueTrash {
            id: mark,
            team_id: c.w.team,
            issue_id: issue,
            // A device with a wrong clock cannot shorten the time.
            deleted_at: 0,
        };
        c.insert(ModelKind::IssueTrash, row.clone()).await;
        c.insert(ModelKind::IssueTrash, row).await;
        let stamped = c
            .store
            .get(c.w.ws, ModelKind::IssueTrash, mark)
            .await
            .unwrap()
            .unwrap();
        assert!(stamped.int("deleted_at") >= 100 * DAY);
        c.clock.0.fetch_add(29 * DAY, Ordering::SeqCst);
        assert_eq!(c.automate().await.purged, 0);
        c.clock.0.fetch_add(2 * DAY, Ordering::SeqCst);
        assert_eq!(c.automate().await.purged, 1);
        let gone = c.store.get(c.w.ws, ModelKind::Issue, issue).await;
        assert!(gone.unwrap().is_none());
        let mark = c.store.get(c.w.ws, ModelKind::IssueTrash, mark).await;
        assert!(mark.unwrap().is_none(), "the mark goes with it");
    });
}

#[test]
fn a_mark_that_names_another_issue_is_refused() {
    block_on(async {
        let c = Ctx::new().await;
        let (a, b) = (c.issue(TODO, &[]).await, c.issue(TODO, &[]).await);
        let row = IssueTrash {
            id: issue_trash_id(a),
            team_id: c.w.team,
            issue_id: b,
            deleted_at: 0,
        };
        let op = Op::Insert {
            model: ModelKind::IssueTrash,
            id: row.id,
            fields: row.to_fields(),
        };
        let r =
            c.e.mutate(&user_ctx(c.w.ws, c.w.owner), tx(vec![op]))
                .await
                .unwrap();
        assert!(matches!(r, ServerMsg::Nack { .. }), "{r:?}");
    });
}
