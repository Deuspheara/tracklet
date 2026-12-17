//! The monthly limit of notification mails of a workspace: past it nothing more is mailed, what
//! was missed stays in the app, and the codes people sign in with never wait for it.
use crate::support::*;
use model::*;
use protocol::*;
use reqwest::Method;
use serde_json::json;
use server::billing::BillingConfig;
use server::billing_stripe::StripeConfig;
use sqlx::PgPool;
use sync_server::Store;
use sync_server::testkit::{new_issue_fields, system_ctx, tx, user_ctx};
use uuid::Uuid;

const MINUTE: i64 = 60_000;

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

/// A workspace one mail short of its limit of two, its owner asking for notification mails.
struct Desk {
    srv: Srv,
    mail: Mailbox,
    ws_id: Uuid,
    team: Uuid,
    owner: Uuid,
    state: Uuid,
    bot: Uuid,
}

impl Desk {
    async fn new(pool: PgPool, billing: BillingConfig) -> Desk {
        let (srv, mail) = server(pool.clone(), |c| {
            c.notification_mail_limit = 2;
            c.billing = billing;
        })
        .await;
        let token = srv.sign_in(&mail, "owner@example.test").await;
        let (status, ws) = srv
            .call(
                Method::POST,
                "/workspaces",
                Some(&token),
                Some(
                    json!({"name": "Acme", "slug": "acme", "team_key": "ACM", "team_name": "Acme"}),
                ),
            )
            .await;
        assert_eq!(status, 200, "{ws}");
        let ws_id: Uuid = text(&ws["id"]).parse().unwrap();
        let team: Uuid = text(&ws["team_id"]).parse().unwrap();
        let st = srv.state.clone();
        let rows = st.store.begin(ws_id).await.unwrap().all().await.unwrap();
        let id_of = |m: ModelKind| rows.iter().find(|r| r.model == m).expect("a row").id;
        let (owner, state) = (id_of(ModelKind::User), id_of(ModelKind::WorkflowState));
        let system = system_ctx(ws_id, owner);
        let apply = async |ctx: &sync_server::AuthCtx, ops: Vec<Op>| {
            let r = st.engine.mutate(ctx, tx(ops)).await.unwrap();
            assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
        };
        let bot = Uuid::now_v7();
        apply(
            &system,
            sync_server::testkit::user_ops(bot, "Bot", USER_AGENT, ROLE_MEMBER, &[team]),
        )
        .await;
        let prefs = EmailPrefs {
            id: email_prefs_id(owner),
            user_id: owner,
            queue_id: ws_id,
            enabled: true,
            digest: false,
            kinds: EMAIL_KINDS_DEFAULT,
        };
        apply(
            &system,
            vec![Op::Insert {
                model: ModelKind::EmailPrefs,
                id: email_prefs_id(owner),
                fields: prefs.to_fields(),
            }],
        )
        .await;
        // The first look only notes where things stand. One mail of the month was already sent.
        server::mail_count::record(&pool, Some(ws_id), server::mail_count::Kind::Notification)
            .await;
        assert_eq!(
            server::notify_mail::run(&st, ws_id, now()).await.unwrap(),
            0
        );
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        Desk {
            srv,
            mail,
            ws_id,
            team,
            owner,
            state,
            bot,
        }
    }

    /// The bot gives the owner an issue: something to be told about.
    async fn assign(&self, title: &str, key: &str) {
        let id = Uuid::now_v7();
        let mut fields = new_issue_fields(self.team, self.state, self.bot, title, key);
        fields.insert("id".into(), Value::Id(id));
        fields.insert("assignee_id".into(), Value::Id(self.owner));
        let op = Op::Insert {
            model: ModelKind::Issue,
            id,
            fields,
        };
        let by_bot = user_ctx(self.ws_id, self.bot);
        let engine = &self.srv.state.engine;
        let r = engine.mutate(&by_bot, tx(vec![op])).await.unwrap();
        assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
    }

    async fn run(&self, at: i64) -> usize {
        server::notify_mail::run(&self.srv.state, self.ws_id, at)
            .await
            .unwrap()
    }

    /// The mails sent for the second and third thing: the first one reaches the limit.
    async fn mails_past_the_limit(&mut self) -> usize {
        self.assign("One", "a1").await;
        assert_eq!(self.run(now() + 2 * MINUTE).await, 1);
        self.mail.next().await;
        self.assign("Two", "a2").await;
        let second = self.run(now() + 4 * MINUTE).await;
        self.assign("Three", "a3").await;
        second + self.run(now() + 8 * MINUTE).await
    }
}

/// A server that sells team seats; nothing here calls the provider.
fn stripe() -> BillingConfig {
    BillingConfig::Stripe(StripeConfig {
        secret_key: "sk_test_x".into(),
        webhook_secret: "whsec_x".into(),
        price_plan: "price_plan".into(),
        price_pack: "price_pack".into(),
        price_seat: None,
        outside_eu: None,
        api_url: "http://127.0.0.1:1".into(),
    })
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_workspace_with_a_member_who_has_the_plan_is_never_limited(pool: PgPool) {
    let billing = BillingConfig::Mock {
        accounts: vec!["owner@example.test".into()],
    };
    let mut desk = Desk::new(pool, billing).await;
    assert_eq!(desk.mails_past_the_limit().await, 2);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_workspace_with_a_running_team_plan_is_never_limited(pool: PgPool) {
    let mut desk = Desk::new(pool.clone(), stripe()).await;
    sqlx::query(
        "INSERT INTO billing_teams (workspace_id, subscription_id, period_sub, running)
         VALUES ($1, 'sub_x', 'sub_x', true)",
    )
    .bind(desk.ws_id)
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(desk.mails_past_the_limit().await, 2);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_team_plan_that_stopped_limits_the_workspace_again(pool: PgPool) {
    let mut desk = Desk::new(pool.clone(), stripe()).await;
    sqlx::query(
        "INSERT INTO billing_teams (workspace_id, subscription_id, period_sub, running)
         VALUES ($1, 'sub_x', 'sub_x', false)",
    )
    .bind(desk.ws_id)
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(desk.mails_past_the_limit().await, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_workspace_past_its_limit_gets_no_more_notification_mails(pool: PgPool) {
    // Selling plans, and nobody here bought one.
    let billing = BillingConfig::Mock { accounts: vec![] };
    let desk = Desk::new(pool, billing).await;
    desk.assign("One", "a1").await;
    assert_eq!(desk.run(now() + 2 * MINUTE).await, 1);
    assert!(desk.mail.next().await.body.contains("ACM-1 One"));

    // The limit is reached: nothing goes out, now or later.
    desk.assign("Two", "a2").await;
    let later = now() + 4 * MINUTE;
    assert_eq!(desk.run(later).await, 0);
    assert_eq!(desk.run(later + MINUTE).await, 0);
    desk.mail.none().await;
    // Both are still in the app.
    let kept = desk
        .srv
        .state
        .store
        .by_index(desk.ws_id, ModelKind::Notification, "user_id", desk.owner)
        .await
        .unwrap();
    assert_eq!(kept.len(), 2);
    // A code to sign in is never held back.
    desk.srv.sign_in(&desk.mail, "other@example.test").await;
}
