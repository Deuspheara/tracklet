//! Credits (real axum + Postgres): what a run costs comes off the month's allowance and then off
//! bought credit, and Stripe's signed events (made here, with a stand-in for its API) are what
//! gives the plan and the credit.
use crate::support;

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use hmac::{Hmac, KeyInit, Mac};
use reqwest::{Method, header};
use serde_json::{Value as J, json};
use server::billing::{self, BillingConfig, MICRO_PER_CREDIT};
use server::billing_stripe::{self, StripeConfig};
use server::operator::erase_account;
use sha2::Sha256;
use sqlx::PgPool;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use support::{Srv, replica};
use uuid::Uuid;

pub(crate) type Forms = Arc<Mutex<Vec<(String, String)>>>;

/// Stripe's API, as far as it is asked: it keeps each form and answers with a page.
async fn provider() -> (String, Forms) {
    let forms = Forms::default();
    async fn take(
        State(forms): State<Forms>,
        uri: axum::http::Uri,
        headers: axum::http::HeaderMap,
        mut body: String,
    ) -> String {
        if let Some(version) = headers.get("stripe-version").and_then(|v| v.to_str().ok()) {
            body = format!("{body}&stripe-version={version}");
        }
        forms.lock().unwrap().push((uri.path().to_string(), body));
        json!({ "url": "https://pay.example.test/page" }).to_string()
    }
    let app = Router::new()
        .route("/v1/checkout/sessions", post(take))
        .route("/v1/billing_portal/sessions", post(take))
        .with_state(forms.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    (url, forms)
}

async fn selling(pool: PgPool) -> (Srv, Forms) {
    shop(pool, false).await
}

async fn shop(pool: PgPool, managed: bool) -> (Srv, Forms) {
    let (api_url, forms) = provider().await;
    let srv = replica(pool, |c| {
        c.dev_auth = true;
        c.billing = BillingConfig::Stripe(StripeConfig {
            secret_key: "sk_test_x".into(),
            webhook_secret: "whsec_x".into(),
            price_plan: "price_plan".into(),
            price_pack: "price_pack".into(),
            price_seat: None,
            managed,
            api_url,
        });
    })
    .await;
    (srv, forms)
}

/// A signed-in browser: its account and its cookie.
pub(crate) async fn browser(srv: &Srv, email: &str) -> (Uuid, String) {
    let r = srv
        .http
        .post(format!("{}/api/web/auth/dev", srv.base))
        .header("x-tracklet-web", "1")
        .json(&json!({ "email": email }))
        .send()
        .await
        .unwrap();
    assert!(r.status().is_success(), "{}", r.status());
    let set = r.headers()[header::SET_COOKIE].to_str().unwrap();
    let cookie = set.split(';').next().unwrap().to_string();
    let account = sqlx::query_scalar("SELECT id FROM accounts WHERE email = $1")
        .bind(email)
        .fetch_one(&srv.state.pg)
        .await
        .unwrap();
    (account, cookie)
}

pub(crate) async fn web(
    srv: &Srv,
    method: Method,
    path: &str,
    cookie: &str,
    body: Option<J>,
) -> (u16, J) {
    let mut r = srv
        .http
        .request(method, format!("{}/api/web{path}", srv.base))
        .header(header::COOKIE, cookie)
        .header("x-tracklet-web", "1");
    if let Some(body) = body {
        r = r.json(&body);
    }
    let r = r.send().await.unwrap();
    (r.status().as_u16(), r.json().await.unwrap_or(J::Null))
}

pub(crate) async fn status(srv: &Srv, cookie: &str) -> J {
    let (s, j) = web(srv, Method::GET, "/billing", cookie, None).await;
    assert_eq!(s, 200, "{j}");
    j
}

pub(crate) fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

/// Send an event signed with `secret`, and give the status.
pub(crate) async fn event(srv: &Srv, secret: &str, event: &J) -> u16 {
    let body = event.to_string();
    let t = now();
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap();
    mac.update(format!("{t}.{body}").as_bytes());
    let hex: String = mac
        .finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    srv.http
        .post(format!("{}/api/billing/stripe/webhook", srv.base))
        .header("stripe-signature", format!("t={t},v1={hex}"))
        .body(body)
        .send()
        .await
        .unwrap()
        .status()
        .as_u16()
}

pub(crate) fn news(id: &str, kind: &str, created: i64, object: J) -> J {
    json!({ "id": id, "type": kind, "created": created, "livemode": false,
            "data": { "object": object } })
}

/// The invoice of the period of `sub` that began at `from`, as current API versions send it.
pub(crate) fn invoice(account: Uuid, sub: &str, id: &str, from: i64) -> J {
    json!({ "id": id, "customer": "cus_1", "billing_reason": "subscription_cycle",
            "parent": { "type": "subscription_details", "subscription_details":
                { "subscription": sub, "metadata": { "account_id": account } } },
            "lines": { "data": [{ "period": { "start": from } }] } })
}

fn subscription(account: Uuid, id: &str, status: &str) -> J {
    json!({ "id": id, "customer": "cus_1", "status": status,
            "metadata": { "account_id": account },
            "items": { "data": [{ "price": { "unit_amount": 900, "currency": "eur" } }] } })
}

pub(crate) async fn spend(srv: &Srv, account: Uuid, micro: i64) {
    let mut tx = srv.state.pg.begin().await.unwrap();
    billing::spend(&srv.state, &mut tx, account, micro)
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_run_costs_the_allowance_first_and_a_month_starts_anew(pool: PgPool) {
    let srv = replica(pool.clone(), |c| {
        c.dev_auth = true;
        c.billing = BillingConfig::Mock { accounts: vec![] };
        c.quotas.free_credits = 2;
    })
    .await;
    let (account, _) = browser(&srv, "someone@example.test").await;
    let can = || billing::agent_runs(&srv.state, account);
    let left = async || {
        billing::wallet(&srv.state, account)
            .await
            .unwrap()
            .left_micro()
    };
    assert!(can().await.unwrap());
    assert_eq!(left().await, 2 * MICRO_PER_CREDIT);
    sqlx::query(
        "INSERT INTO ai_wallets (account_id, period, bought_micro) VALUES ($1, '2000-01-01', 5000)",
    )
    .bind(account)
    .execute(&pool)
    .await
    .unwrap();
    // The allowance and 3000 of what was bought.
    spend(&srv, account, 2 * MICRO_PER_CREDIT + 3_000).await;
    assert_eq!(left().await, 2_000);
    // A turn may cost more than is left; then nothing more starts.
    spend(&srv, account, 9_000).await;
    assert_eq!(left().await, -7_000);
    assert!(!can().await.unwrap());
    // The next month has its allowance again, less what is owed.
    sqlx::query("UPDATE ai_wallets SET period = '2000-01-01'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(left().await, 2 * MICRO_PER_CREDIT - 7_000);
    assert!(can().await.unwrap());
}

#[sqlx::test(migrations = "../../migrations")]
async fn with_billing_off_nothing_is_counted_or_sold(pool: PgPool) {
    let srv = replica(pool.clone(), |c| c.dev_auth = true).await;
    let (account, cookie) = browser(&srv, "anyone@example.test").await;
    spend(&srv, account, 1_000_000_000).await;
    assert!(billing::agent_runs(&srv.state, account).await.unwrap());
    let wallets: i64 = sqlx::query_scalar("SELECT count(*) FROM ai_wallets")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(wallets, 0);
    let j = status(&srv, &cookie).await;
    assert_eq!((&j["enabled"], &j["sells"]), (&json!(false), &json!(false)));
    assert_eq!(j["storage_limit_bytes"], J::Null);
    let buy = Some(json!({ "product": "plan" }));
    let (s, _) = web(&srv, Method::POST, "/billing/checkout", &cookie, buy).await;
    assert_eq!(s, 404);
    assert_eq!(
        event(&srv, "whsec_x", &news("evt_1", "x", now(), json!({}))).await,
        404
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_paid_pack_adds_credit_once(pool: PgPool) {
    let (srv, forms) = selling(pool).await;
    let (account, cookie) = browser(&srv, "buyer@example.test").await;
    assert_eq!(status(&srv, &cookie).await["credits_left"], 0);
    let buy = Some(json!({ "product": "credits" }));
    let (s, j) = web(&srv, Method::POST, "/billing/checkout", &cookie, buy).await;
    assert_eq!(
        (s, j["url"].as_str()),
        (200, Some("https://pay.example.test/page"))
    );
    let (path, form) = forms.lock().unwrap()[0].clone();
    assert_eq!(path, "/v1/checkout/sessions");
    assert!(
        form.contains(&format!("client_reference_id={account}")),
        "{form}"
    );
    assert!(
        form.contains("mode=payment") && form.contains("price_pack"),
        "{form}"
    );
    // Their email, to fill in the page, and nothing else about the person.
    assert!(
        form.contains("customer_email=buyer%40example.test"),
        "{form}"
    );
    assert_eq!(form.matches("buyer").count(), 1, "{form}");
    // Asking is not paying.
    assert_eq!(status(&srv, &cookie).await["credits_left"], 0);

    let paid = |id: &str, state: &str| {
        let session = json!({ "client_reference_id": account, "customer": "cus_1",
            "mode": "payment", "payment_status": state, "amount_total": 900, "currency": "eur",
            "metadata": { "credits": "500" } });
        news(id, "checkout.session.completed", now(), session)
    };
    // Not signed with the secret, of live mode, or not paid: no credit.
    assert_eq!(event(&srv, "whsec_y", &paid("evt_1", "paid")).await, 400);
    let mut live = paid("evt_1", "paid");
    live["livemode"] = json!(true);
    assert_eq!(event(&srv, "whsec_x", &live).await, 400);
    assert_eq!(event(&srv, "whsec_x", &paid("evt_0", "unpaid")).await, 200);
    assert_eq!(status(&srv, &cookie).await["credits_left"], 0);

    for _ in 0..2 {
        assert_eq!(event(&srv, "whsec_x", &paid("evt_1", "paid")).await, 200);
        assert_eq!(status(&srv, &cookie).await["credits_left"], 500);
    }
    let (s, _) = web(&srv, Method::POST, "/billing/portal", &cookie, None).await;
    assert_eq!(s, 200);
    assert!(
        forms
            .lock()
            .unwrap()
            .last()
            .unwrap()
            .1
            .contains("customer=cus_1")
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn managed_payments_leaves_the_payment_methods_to_stripe(pool: PgPool) {
    for (managed, product) in [(true, "plan"), (true, "credits"), (false, "credits")] {
        let (srv, forms) = shop(pool.clone(), managed).await;
        let email = format!("{product}-{managed}@example.test");
        let (_, cookie) = browser(&srv, &email).await;
        let buy = Some(json!({ "product": product }));
        let (s, j) = web(&srv, Method::POST, "/billing/checkout", &cookie, buy).await;
        assert_eq!(s, 200, "{j}");
        let form = forms.lock().unwrap()[0].1.clone();
        let asked = [
            "managed_payments%5Benabled%5D=true",
            "stripe-version=2025-03-31.basil",
        ];
        for part in asked {
            assert_eq!(form.contains(part), managed, "{form}");
        }
        assert_eq!(form.contains("payment_method_types"), !managed, "{form}");
        // Refused by Stripe on a managed checkout.
        for part in ["automatic_tax", "tax_id_collection", "customer_update"] {
            assert!(!form.contains(part), "{form}");
        }
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_slow_payment_adds_credit_when_it_arrives(pool: PgPool) {
    let (srv, _) = selling(pool).await;
    let (account, cookie) = browser(&srv, "slow@example.test").await;
    let session = |state: &str| {
        json!({ "client_reference_id": account, "customer": "cus_1",
            "mode": "payment", "payment_status": state, "amount_total": 900, "currency": "eur",
            "metadata": { "credits": "500" } })
    };
    let done = news(
        "evt_1",
        "checkout.session.completed",
        now(),
        session("unpaid"),
    );
    assert_eq!(event(&srv, "whsec_x", &done).await, 200);
    assert_eq!(status(&srv, &cookie).await["credits_left"], 0);
    let kind = "checkout.session.async_payment_succeeded";
    let paid = news("evt_2", kind, now(), session("paid"));
    for _ in 0..2 {
        assert_eq!(event(&srv, "whsec_x", &paid).await, 200);
        assert_eq!(status(&srv, &cookie).await["credits_left"], 500);
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_plan_follows_the_subscription_whatever_order_the_news_come_in(pool: PgPool) {
    let (srv, _) = selling(pool).await;
    let (account, cookie) = browser(&srv, "member@example.test").await;
    let tell = async |id: &str, kind: &str, at: i64, sub: &str, state: &str| {
        let kind = format!("customer.subscription.{kind}");
        let object = subscription(account, sub, state);
        assert_eq!(
            event(&srv, "whsec_x", &news(id, &kind, at, object)).await,
            200
        );
        status(&srv, &cookie).await["plan"].as_bool().unwrap()
    };
    for (sub, paid) in [("sub_1", "in_1"), ("sub_2", "in_2")] {
        let object = invoice(account, sub, paid, now());
        let told = news(paid, "invoice.paid", 90, object);
        assert_eq!(event(&srv, "whsec_x", &told).await, 200);
    }
    assert!(tell("e1", "updated", 100, "sub_1", "active").await);
    // Late news of how it began.
    assert!(tell("e0", "created", 100, "sub_1", "incomplete").await);
    // Another subscription that ends takes nothing from this one.
    assert!(tell("e2", "deleted", 110, "sub_0", "canceled").await);
    assert_eq!(status(&srv, &cookie).await["monthly_credits"], 400);
    let buy = Some(json!({ "product": "plan" }));
    let (s, _) = web(&srv, Method::POST, "/billing/checkout", &cookie, buy).await;
    assert_eq!(s, 409);
    assert!(!tell("e3", "deleted", 120, "sub_1", "canceled").await);
    // An older "active" does not bring it back.
    assert!(!tell("e4", "updated", 115, "sub_1", "active").await);
    assert!(tell("e5", "updated", 130, "sub_2", "active").await);
}

/// Stripe's subscriptions: those that run, and a switch that makes it fail.
#[derive(Default)]
struct Subscriptions {
    running: Mutex<Vec<String>>,
    down: AtomicBool,
}

impl Subscriptions {
    fn running(&self) -> Vec<String> {
        self.running.lock().unwrap().clone()
    }

    fn start(&self, id: &str) {
        self.running.lock().unwrap().push(id.into());
    }
}

async fn subscriptions() -> (String, Arc<Subscriptions>) {
    let kept = Arc::new(Subscriptions::default());
    async fn list(State(kept): State<Arc<Subscriptions>>) -> (StatusCode, Json<J>) {
        if kept.down.load(SeqCst) {
            return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({})));
        }
        let data: Vec<J> = kept
            .running()
            .iter()
            .map(|id| json!({ "id": id }))
            .collect();
        (
            StatusCode::OK,
            Json(json!({ "data": data, "has_more": false })),
        )
    }
    async fn one(
        State(kept): State<Arc<Subscriptions>>,
        method: axum::http::Method,
        Path(id): Path<String>,
    ) -> (StatusCode, Json<J>) {
        if kept.down.load(SeqCst) {
            return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({})));
        }
        let mut running = kept.running.lock().unwrap();
        if method == Method::DELETE && running.contains(&id) {
            running.retain(|r| *r != id);
            return (StatusCode::OK, Json(json!({ "status": "canceled" })));
        }
        let gone = json!({ "error": { "code": "resource_missing" } });
        (StatusCode::NOT_FOUND, Json(gone))
    }
    let app = Router::new()
        .route("/v1/subscriptions", get(list))
        .route("/v1/subscriptions/{id}", get(one).delete(one))
        .with_state(kept.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    (url, kept)
}

fn stripe(api_url: String) -> BillingConfig {
    BillingConfig::Stripe(StripeConfig {
        secret_key: "sk_test_x".into(),
        webhook_secret: "whsec_x".into(),
        price_plan: "price_plan".into(),
        price_pack: "price_pack".into(),
        price_seat: None,
        managed: false,
        api_url,
    })
}

async fn queued(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar("SELECT target FROM billing_cancellations ORDER BY target")
        .fetch_all(pool)
        .await
        .unwrap()
}

/// The webhook cancels after it has answered.
async fn all_cancelled(pool: &PgPool, kept: &Subscriptions) {
    for _ in 0..100 {
        if kept.running().is_empty() && queued(pool).await.is_empty() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("still running: {:?}", kept.running());
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_deleted_account_is_charged_no_more_even_if_stripe_is_down(pool: PgPool) {
    let (api_url, kept) = subscriptions().await;
    let srv = replica(pool.clone(), |c| {
        c.dev_auth = true;
        c.billing = stripe(api_url);
    })
    .await;
    let (account, _) = browser(&srv, "leaving@example.test").await;
    // Two checkouts were both paid; only the later one is known by name.
    kept.start("sub_1");
    kept.start("sub_2");
    let started = news(
        "evt_1",
        "customer.subscription.created",
        now(),
        subscription(account, "sub_1", "active"),
    );
    assert_eq!(event(&srv, "whsec_x", &started).await, 200);

    kept.down.store(true, SeqCst);
    erase_account(&srv.state, "leaving@example.test", true)
        .await
        .unwrap();
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM accounts WHERE id = $1")
        .bind(account)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
    assert_eq!(queued(&pool).await, ["cus_1", "sub_1"]);
    assert_eq!(kept.running(), ["sub_1", "sub_2"]);

    kept.down.store(false, SeqCst);
    billing_stripe::cancel_due(&srv.state).await.unwrap();
    assert_eq!(kept.running(), Vec::<String>::new());
    assert_eq!(queued(&pool).await, Vec::<String>::new());
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_payment_finished_after_the_deletion_is_cancelled(pool: PgPool) {
    let (api_url, kept) = subscriptions().await;
    let srv = replica(pool.clone(), |c| {
        c.dev_auth = true;
        c.billing = stripe(api_url);
    })
    .await;
    let (account, _) = browser(&srv, "gone@example.test").await;
    erase_account(&srv.state, "gone@example.test", true)
        .await
        .unwrap();
    assert_eq!(queued(&pool).await, Vec::<String>::new());

    // An account this server never had, say another server's: not ours to cancel.
    kept.start("sub_9");
    let theirs = news(
        "evt_1",
        "customer.subscription.created",
        now(),
        subscription(Uuid::new_v4(), "sub_9", "active"),
    );
    assert_eq!(event(&srv, "whsec_x", &theirs).await, 200);
    assert_eq!(queued(&pool).await, Vec::<String>::new());
    assert_eq!(kept.running(), ["sub_9"]);
    kept.running.lock().unwrap().clear();

    kept.start("sub_1");
    let late = news(
        "evt_2",
        "customer.subscription.created",
        now(),
        subscription(account, "sub_1", "active"),
    );
    assert_eq!(event(&srv, "whsec_x", &late).await, 200);
    all_cancelled(&pool, &kept).await;

    kept.start("sub_3");
    let session = json!({ "client_reference_id": account, "customer": "cus_2",
                          "subscription": "sub_3", "mode": "subscription" });
    let done = news("evt_3", "checkout.session.completed", now(), session);
    assert_eq!(event(&srv, "whsec_x", &done).await, 200);
    all_cancelled(&pool, &kept).await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn deleting_an_account_where_nothing_is_sold_queues_nothing(pool: PgPool) {
    for (address, billing) in [
        ("off@example.test", BillingConfig::Off),
        (
            "mock@example.test",
            BillingConfig::Mock {
                accounts: vec!["mock@example.test".into()],
            },
        ),
    ] {
        let srv = replica(pool.clone(), |c| {
            c.dev_auth = true;
            c.billing = billing;
        })
        .await;
        browser(&srv, address).await;
        erase_account(&srv.state, address, true).await.unwrap();
    }
    let kept: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM billing_closed)
              + (SELECT count(*) FROM billing_cancellations)
              + (SELECT count(*) FROM billing_entitlements)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(kept, 0);
}
