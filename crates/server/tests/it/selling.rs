//! What selling must not get wrong (real axum + Postgres, a stand-in for Stripe): one running
//! subscription per person, credit taken back with the money, an allowance for each billing
//! period, and nothing given for another price.
use crate::credits::{browser, event, invoice, news, now, spend, status, web};
use crate::support;

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use reqwest::Method;
use serde_json::{Value as J, json};
use server::billing::{BillingConfig, MICRO_PER_CREDIT};
use server::billing_stripe::StripeConfig;
use sqlx::PgPool;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use support::{Srv, replica};
use uuid::Uuid;

/// Stripe's payment pages and subscriptions, by id, with their status.
#[derive(Default)]
pub(crate) struct Stripe {
    sessions: Mutex<BTreeMap<String, J>>,
    subscriptions: Mutex<BTreeMap<String, String>>,
    /// The forms the payment pages were opened with, and those that changed subscriptions.
    pub(crate) opened: Mutex<Vec<Form>>,
    pub(crate) updated: Mutex<Vec<Form>>,
    /// The forms the billing portal was asked with.
    pub(crate) portals: Mutex<Vec<Form>>,
    /// A charge for more seats then waits for the payer.
    pub(crate) charges_wait: std::sync::atomic::AtomicBool,
    /// The card of a waiting charge was refused, and the API version is a newer one.
    pub(crate) card_declined: std::sync::atomic::AtomicBool,
    pub(crate) voided: Mutex<Vec<String>>,
}

pub(crate) type Form = BTreeMap<String, String>;

fn form(body: &str) -> Form {
    url::form_urlencoded::parse(body.as_bytes())
        .into_owned()
        .collect()
}

impl Stripe {
    fn session(&self, id: &str) -> J {
        self.sessions.lock().unwrap()[id].clone()
    }

    pub(crate) fn pages(&self) -> usize {
        self.sessions.lock().unwrap().len()
    }

    /// The person paid on a page; Stripe's event may still be on its way.
    pub(crate) fn pay(&self, session: &str, subscription: &str) {
        let paid = json!({ "status": "complete", "subscription": subscription });
        self.sessions.lock().unwrap().insert(session.into(), paid);
        self.set(subscription, "active");
    }

    /// Whether the subscription gets cancelled: the server asks for it after it answered.
    pub(crate) async fn cancelled(&self, subscription: &str) -> bool {
        for _ in 0..100 {
            if self.subscriptions.lock().unwrap()[subscription] == "canceled" {
                return true;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        false
    }

    pub(crate) fn set(&self, subscription: &str, status: &str) {
        let mut all = self.subscriptions.lock().unwrap();
        all.insert(subscription.into(), status.into());
    }
}

async fn stripe() -> (String, Arc<Stripe>) {
    let kept = Arc::new(Stripe::default());
    async fn open(State(kept): State<Arc<Stripe>>, body: String) -> Json<J> {
        kept.opened.lock().unwrap().push(form(&body));
        let mut all = kept.sessions.lock().unwrap();
        let id = format!("cs_{}", all.len() + 1);
        all.insert(id.clone(), json!({ "status": "open" }));
        Json(json!({ "id": id, "url": "https://pay.example.test/page" }))
    }
    async fn page(State(kept): State<Arc<Stripe>>, Path(id): Path<String>) -> Json<J> {
        Json(kept.session(&id))
    }
    async fn expire(
        State(kept): State<Arc<Stripe>>,
        Path(id): Path<String>,
    ) -> (StatusCode, Json<J>) {
        let mut all = kept.sessions.lock().unwrap();
        if all[&id]["status"] != "open" {
            return (StatusCode::BAD_REQUEST, Json(json!({ "error": {} })));
        }
        all.insert(id, json!({ "status": "expired" }));
        (StatusCode::OK, Json(json!({ "status": "expired" })))
    }
    async fn list(State(kept): State<Arc<Stripe>>) -> Json<J> {
        let data: Vec<J> = kept
            .subscriptions
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, status)| *status != "canceled")
            .map(|(id, status)| json!({ "id": id, "status": status }))
            .collect();
        Json(json!({ "data": data, "has_more": false }))
    }
    async fn one(State(kept): State<Arc<Stripe>>, Path(id): Path<String>) -> (StatusCode, Json<J>) {
        match kept.subscriptions.lock().unwrap().get(&id) {
            Some(status) => (StatusCode::OK, Json(json!({ "id": id, "status": status }))),
            None => {
                let gone = json!({ "error": { "code": "resource_missing" } });
                (StatusCode::NOT_FOUND, Json(gone))
            }
        }
    }
    async fn end(State(kept): State<Arc<Stripe>>, Path(id): Path<String>) -> Json<J> {
        kept.set(&id, "canceled");
        Json(json!({ "id": id, "status": "canceled" }))
    }
    async fn change(State(kept): State<Arc<Stripe>>, body: String) -> Json<J> {
        let asked = form(&body);
        kept.updated.lock().unwrap().push(asked.clone());
        let charged = asked.contains_key("payment_behavior");
        if charged && kept.charges_wait.load(std::sync::atomic::Ordering::SeqCst) {
            let mut invoice = json!({ "id": "in_wait", "payment_intent": "pi_wait",
                "hosted_invoice_url": "https://pay.example.test/invoice" });
            if kept.card_declined.load(std::sync::atomic::Ordering::SeqCst) {
                invoice.as_object_mut().unwrap().remove("payment_intent");
            }
            return Json(json!({ "pending_update": {}, "latest_invoice": invoice }));
        }
        let seats: i64 = asked["items[0][quantity]"].parse().unwrap();
        Json(json!({ "items": { "data": [{ "quantity": seats }] }, "pending_update": null }))
    }
    async fn portal(State(kept): State<Arc<Stripe>>, body: String) -> Json<J> {
        kept.portals.lock().unwrap().push(form(&body));
        Json(json!({ "url": "https://pay.example.test/portal" }))
    }
    async fn payments() -> Json<J> {
        Json(json!({ "data": [{ "payment": { "payment_intent": "pi_wait" } }] }))
    }
    async fn intent(State(kept): State<Arc<Stripe>>) -> Json<J> {
        let declined = kept.card_declined.load(std::sync::atomic::Ordering::SeqCst);
        let status = if declined {
            "requires_payment_method"
        } else {
            "requires_action"
        };
        Json(json!({ "status": status }))
    }
    async fn void(State(kept): State<Arc<Stripe>>, Path(id): Path<String>) -> Json<J> {
        kept.voided.lock().unwrap().push(id);
        Json(json!({ "status": "void" }))
    }
    let app = Router::new()
        .route("/v1/invoice_payments", get(payments))
        .route("/v1/payment_intents/{id}", get(intent))
        .route("/v1/invoices/{id}/void", post(void))
        .route("/v1/billing_portal/sessions", post(portal))
        .route("/v1/checkout/sessions", post(open))
        .route("/v1/checkout/sessions/{id}", get(page))
        .route("/v1/checkout/sessions/{id}/expire", post(expire))
        .route("/v1/subscriptions", get(list))
        .route("/v1/subscriptions/{id}", get(one).delete(end).post(change))
        .with_state(kept.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    (url, kept)
}

pub(crate) struct Shop {
    pub(crate) srv: Srv,
    pub(crate) stripe: Arc<Stripe>,
    pub(crate) account: Uuid,
    pub(crate) cookie: String,
}

pub(crate) async fn shop(pool: PgPool) -> Shop {
    let (api_url, stripe) = stripe().await;
    let srv = replica(pool, |c| {
        c.dev_auth = true;
        c.billing = BillingConfig::Stripe(StripeConfig {
            secret_key: "sk_test_x".into(),
            webhook_secret: "whsec_x".into(),
            price_plan: "price_plan".into(),
            price_pack: "price_pack".into(),
            price_seat: Some("price_seat".into()),
            price_plan_outside_eu: None,
            api_url,
        });
    })
    .await;
    let (account, cookie) = browser(&srv, "buyer@example.test").await;
    Shop {
        srv,
        stripe,
        account,
        cookie,
    }
}

impl Shop {
    async fn buy_plan(&self) -> u16 {
        self.asked_for_plan().await.0
    }

    async fn asked_for_plan(&self) -> (u16, J) {
        let buy = Some(json!({ "product": "plan" }));
        let path = "/billing/checkout";
        web(&self.srv, Method::POST, path, &self.cookie, buy).await
    }

    /// News that the invoice `id`, for the period that began at `from`, is paid.
    pub(crate) async fn invoice_paid(&self, id: &str, from: i64) {
        let object = invoice(self.account, "sub_1", id, from);
        let event = format!("paid_{id}");
        self.tell(&event, "invoice.paid", now(), object).await;
    }

    /// News that the payment `intent` paid the invoice `id`.
    pub(crate) async fn paid_with(&self, id: &str, intent: &str) {
        let object = json!({ "invoice": id, "status": "paid",
            "payment": { "type": "payment_intent", "payment_intent": intent } });
        let event = format!("with_{intent}");
        self.tell(&event, "invoice_payment.paid", now(), object)
            .await;
    }

    pub(crate) async fn tell(&self, id: &str, kind: &str, at: i64, object: J) {
        let told = news(id, kind, at, object);
        assert_eq!(event(&self.srv, "whsec_x", &told).await, 200);
    }

    async fn credits(&self) -> i64 {
        status(&self.srv, &self.cookie).await["credits_left"]
            .as_i64()
            .unwrap()
    }

    async fn has_plan(&self) -> bool {
        status(&self.srv, &self.cookie).await["plan"]
            .as_bool()
            .unwrap()
    }

    async fn use_up(&self, credits: i64) {
        spend(&self.srv, self.account, credits * MICRO_PER_CREDIT).await;
    }

    /// News of the plan's subscription, in the billing period that began at `from`.
    pub(crate) async fn subscription(
        &self,
        id: &str,
        at: i64,
        state: &str,
        from: i64,
        price: (i64, &str),
    ) {
        let object = json!({ "id": "sub_1", "customer": "cus_1", "status": state,
            "metadata": { "account_id": self.account },
            "items": { "data": [{ "current_period_start": from,
                "price": { "unit_amount": price.0, "currency": price.1 } }] } });
        self.tell(id, "customer.subscription.updated", at, object)
            .await;
    }

    /// A pack of 500 credits, paid with the payment `intent`.
    async fn pack(&self, id: &str, intent: &str, paid: (i64, &str)) {
        let session = json!({ "client_reference_id": self.account, "customer": "cus_1",
            "mode": "payment", "payment_status": "paid", "payment_intent": intent,
            "amount_total": paid.0, "currency": paid.1, "metadata": { "credits": "500" } });
        self.tell(id, "checkout.session.completed", now(), session)
            .await;
    }

    async fn refunded(&self, id: &str, intent: &str, back: i64) {
        let charge = json!({ "payment_intent": intent, "amount": 900, "amount_refunded": back });
        self.tell(id, "charge.refunded", now(), charge).await;
    }

    pub(crate) async fn closed(&self, id: &str, intent: &str, status: &str) {
        let dispute = json!({ "payment_intent": intent, "amount": 900, "status": status });
        self.tell(id, "charge.dispute.closed", now(), dispute).await;
    }

    pub(crate) async fn dispute(&self, id: &str, kind: &str, at: i64, intent: &str) {
        let kind = format!("charge.dispute.{kind}");
        let dispute = json!({ "payment_intent": intent, "amount": 900 });
        self.tell(id, &kind, at, dispute).await;
    }
}

const PRICE: (i64, &str) = (900, "eur");

#[sqlx::test(migrations = "../../migrations")]
async fn a_new_payment_page_for_the_plan_closes_the_one_before(pool: PgPool) {
    let shop = shop(pool).await;
    assert_eq!(shop.buy_plan().await, 200);
    assert_eq!(shop.buy_plan().await, 200);
    assert_eq!(shop.stripe.session("cs_1")["status"], "expired");
    assert_eq!(shop.stripe.session("cs_2")["status"], "open");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_plan_paid_but_not_yet_told_of_is_not_sold_again(pool: PgPool) {
    let shop = shop(pool).await;
    assert_eq!(shop.buy_plan().await, 200);
    shop.stripe.pay("cs_1", "sub_1");
    assert_eq!(shop.buy_plan().await, 409);
    assert_eq!(shop.stripe.pages(), 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_unpaid_subscription_is_not_bought_a_second_time(pool: PgPool) {
    let shop = shop(pool).await;
    for (id, state) in [("e1", "active"), ("e2", "past_due")] {
        shop.stripe.set("sub_1", state);
        shop.subscription(id, now(), state, now(), PRICE).await;
    }
    assert!(!shop.has_plan().await);
    assert_eq!(shop.buy_plan().await, 200);
    assert_eq!(shop.stripe.pages(), 0, "the portal, not a new subscription");
    // Once it has ended, the plan is for sale again.
    shop.stripe.set("sub_1", "canceled");
    assert_eq!(shop.buy_plan().await, 200);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_refund_takes_back_the_credit_that_is_not_spent_yet(pool: PgPool) {
    let shop = shop(pool).await;
    shop.pack("e1", "pi_1", PRICE).await;
    shop.use_up(200).await;
    // Half of the money back: half of the pack.
    shop.refunded("e2", "pi_1", 450).await;
    assert_eq!(shop.credits().await, 50);
    shop.refunded("e3", "pi_1", 450).await;
    assert_eq!(shop.credits().await, 50);
    // All of it back: what was spent is not owed.
    shop.refunded("e4", "pi_1", 900).await;
    assert_eq!(shop.credits().await, 0);
    shop.pack("e5", "pi_2", PRICE).await;
    assert_eq!(shop.credits().await, 500);
    // A refund that arrives before the news of its payment.
    shop.refunded("e6", "pi_3", 900).await;
    shop.pack("e7", "pi_3", PRICE).await;
    assert_eq!(shop.credits().await, 500);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_chargeback_takes_the_credit_and_winning_it_gives_it_back(pool: PgPool) {
    let shop = shop(pool).await;
    shop.pack("e1", "pi_1", PRICE).await;
    shop.use_up(100).await;
    shop.dispute("e2", "funds_withdrawn", 100, "pi_1").await;
    assert_eq!(shop.credits().await, 0);
    shop.dispute("e3", "funds_reinstated", 200, "pi_1").await;
    assert_eq!(shop.credits().await, 400);
    // Late news of the withdrawal changes nothing.
    shop.dispute("e4", "funds_withdrawn", 100, "pi_1").await;
    assert_eq!(shop.credits().await, 400);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_allowance_is_for_a_billing_period_not_a_calendar_month(pool: PgPool) {
    let shop = shop(pool.clone()).await;
    let day = 24 * 3600;
    let (first, second) = (now() - 40 * day, now() - 10 * day);
    shop.subscription("e1", 100, "active", first, PRICE).await;
    shop.invoice_paid("in_1", first).await;
    shop.use_up(100).await;
    assert_eq!(shop.credits().await, 300);
    let same: bool = sqlx::query_scalar(
        "SELECT period = (to_timestamp($1) AT TIME ZONE 'utc')::date FROM ai_wallets",
    )
    .bind(first as f64)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(same, "counted for another period than the one that is paid");
    // Renewed: a new allowance, whatever the calendar says.
    shop.subscription("e2", 200, "active", second, PRICE).await;
    assert_eq!(shop.credits().await, 300, "the renewal is not paid yet");
    shop.invoice_paid("in_2", second).await;
    assert_eq!(shop.credits().await, 400);
    // Unpaid for a while, spending bought credit: what was used in the period stays used.
    shop.use_up(100).await;
    shop.pack("e3", "pi_1", PRICE).await;
    shop.subscription("e4", 300, "past_due", second, PRICE)
        .await;
    shop.use_up(50).await;
    shop.subscription("e5", 400, "active", second, PRICE).await;
    assert_eq!(shop.credits().await, 300 + 450);
}

#[sqlx::test(migrations = "../../migrations")]
async fn another_amount_or_currency_gives_nothing(pool: PgPool) {
    let shop = shop(pool).await;
    for (id, intent, paid) in [("e1", "pi_1", (100, "eur")), ("e2", "pi_2", (900, "huf"))] {
        shop.pack(id, intent, paid).await;
        assert_eq!(shop.credits().await, 0);
    }
    for (id, at, price) in [("e3", 100, (100, "eur")), ("e4", 200, (900, "huf"))] {
        shop.subscription(id, at, "active", now(), price).await;
        assert!(!shop.has_plan().await);
    }
    shop.subscription("e5", 300, "active", now(), PRICE).await;
    shop.invoice_paid("in_1", now()).await;
    assert!(shop.has_plan().await);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_plan_waits_for_its_first_invoice_to_be_paid(pool: PgPool) {
    let shop = shop(pool).await;
    shop.subscription("e1", 100, "active", now(), PRICE).await;
    assert!(!shop.has_plan().await);
    assert_eq!(shop.credits().await, 0);
    shop.invoice_paid("in_1", now()).await;
    assert!(shop.has_plan().await);
    assert_eq!(shop.credits().await, 400);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_disputed_plan_payment_suspends_the_plan(pool: PgPool) {
    let shop = shop(pool).await;
    let day = 24 * 3600;
    shop.invoice_paid("in_1", now() - day).await;
    shop.paid_with("in_1", "pi_1").await;
    shop.subscription("e1", 100, "active", now() - day, PRICE)
        .await;
    assert_eq!(shop.credits().await, 400);
    shop.use_up(100).await;
    shop.dispute("e2", "funds_withdrawn", now() - 60, "pi_1")
        .await;
    assert!(!shop.has_plan().await);
    assert_eq!(shop.credits().await, 0);
    // Later news of the subscription does not bring it back; winning the dispute does.
    shop.subscription("e3", 200, "active", now() - day, PRICE)
        .await;
    assert!(!shop.has_plan().await);
    shop.dispute("e4", "funds_reinstated", now() - 30, "pi_1")
        .await;
    assert!(shop.has_plan().await);
    assert_eq!(shop.credits().await, 300);
    // A lost one holds until a later period is paid for.
    shop.dispute("e5", "funds_withdrawn", now(), "pi_1").await;
    assert!(!shop.has_plan().await);
    shop.invoice_paid("in_2", now() + day).await;
    assert!(shop.has_plan().await);
    assert_eq!(shop.credits().await, 400);
}

/// API versions before 2025 name the subscription and the payment on the invoice itself.
#[sqlx::test(migrations = "../../migrations")]
async fn an_older_invoice_is_understood(pool: PgPool) {
    let shop = shop(pool).await;
    shop.subscription("e1", 100, "active", now(), PRICE).await;
    let old = json!({ "id": "in_1", "customer": "cus_1", "billing_reason": "subscription_create",
        "subscription": "sub_1", "payment_intent": "pi_1",
        "subscription_details": { "metadata": { "account_id": shop.account } },
        "lines": { "data": [{ "period": { "start": now() - 60 } }] } });
    shop.tell("e2", "invoice.paid", now(), old).await;
    assert!(shop.has_plan().await);
    shop.dispute("e3", "funds_withdrawn", now(), "pi_1").await;
    assert!(!shop.has_plan().await);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_won_dispute_leaves_an_earlier_refund_in_place(pool: PgPool) {
    let shop = shop(pool).await;
    shop.pack("e1", "pi_1", PRICE).await;
    shop.refunded("e2", "pi_1", 450).await;
    shop.use_up(250).await;
    shop.dispute("e3", "funds_withdrawn", 100, "pi_1").await;
    shop.dispute("e4", "funds_reinstated", 200, "pi_1").await;
    assert_eq!(
        shop.credits().await,
        0,
        "half of the pack is still refunded"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_failed_payment_leads_to_the_billing_portal(pool: PgPool) {
    let shop = shop(pool).await;
    for (id, at, state) in [("e1", 100, "active"), ("e2", 200, "past_due")] {
        shop.stripe.set("sub_1", state);
        shop.subscription(id, at, state, now(), PRICE).await;
    }
    let (status, answer) = shop.asked_for_plan().await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["url"], "https://pay.example.test/portal");
    assert_eq!(shop.stripe.pages(), 0, "no second subscription is offered");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_lost_dispute_ends_the_subscription_it_paid(pool: PgPool) {
    let shop = shop(pool).await;
    let from = now() - 3600;
    shop.stripe.set("sub_1", "active");
    shop.subscription("e1", 100, "active", from, PRICE).await;
    shop.invoice_paid("in_1", from).await;
    shop.paid_with("in_1", "pi_1").await;
    shop.dispute("e2", "funds_withdrawn", 200, "pi_1").await;
    // Won by this server, or a pack that was lost: nothing is cancelled.
    shop.closed("e3", "pi_1", "won").await;
    shop.closed("e4", "pi_9", "lost").await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert_eq!(shop.stripe.subscriptions.lock().unwrap()["sub_1"], "active");
    shop.closed("e5", "pi_1", "lost").await;
    assert!(shop.stripe.cancelled("sub_1").await);
}
