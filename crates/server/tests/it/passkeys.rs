//! Passkeys (TRK-455, real Postgres): made shortly after signing in, then enough on their own;
//! every answer is checked, and removing one ends what it opened. The device is played by a key
//! in software.
use crate::{second_factor, support};

use aws_lc_rs::{
    digest,
    rand::{SecureRandom, SystemRandom},
    signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair},
};
use reqwest::Method;
use serde_cbor_2::Value;
use serde_json::{Value as J, json};
use server::{config::ReviewConfig, vault::VaultKeys};
use sqlx::PgPool;
use support::*;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};

const SITE: &str = "https://tracklet.test";
const PRESENT: u8 = 0x01;
const VERIFIED: u8 = 0x04;
const WITH_KEY: u8 = 0x40;

async fn web(
    srv: &Srv,
    method: Method,
    path: &str,
    token: Option<&str>,
    body: Option<J>,
) -> (u16, J) {
    let mut r = srv
        .http
        .request(method, format!("{}/api/web{path}", srv.base))
        .header("x-tracklet-web", "1");
    if let Some(t) = token {
        r = r.bearer_auth(t);
    }
    if let Some(b) = body {
        r = r.json(&b);
    }
    let resp = r.send().await.unwrap();
    (resp.status().as_u16(), resp.json().await.unwrap_or(J::Null))
}

/// Sign in by mail from a phone: the app's session token.
async fn phone(srv: &Srv, mail: &Mailbox, email: &str) -> String {
    let body = json!({ "email": email, "app": "ios" });
    let (status, _) = web(srv, Method::POST, "/auth/email", None, Some(body)).await;
    assert_eq!(status, 200);
    let code = mail.next().await.code();
    let body = json!({ "email": email, "code": code, "device": "Phone" });
    let (status, session) = web(srv, Method::POST, "/auth/verify", None, Some(body)).await;
    assert_eq!(status, 200, "{session}");
    text(&session["token"])
}

fn sha256(data: &[u8]) -> Vec<u8> {
    digest::digest(&digest::SHA256, data).as_ref().to_vec()
}

/// A device holding one passkey.
struct Device {
    key: EcdsaKeyPair,
    id: Vec<u8>,
    /// The account the key was made for, as the server named it.
    user: String,
    origin: String,
}

impl Device {
    fn new() -> Device {
        let mut id = vec![0; 32];
        SystemRandom::new().fill(&mut id).unwrap();
        Device {
            key: EcdsaKeyPair::generate(&ECDSA_P256_SHA256_ASN1_SIGNING).unwrap(),
            id,
            user: String::new(),
            origin: SITE.into(),
        }
    }

    fn client(&self, kind: &str, options: &J) -> Vec<u8> {
        let challenge = &options["publicKey"]["challenge"];
        serde_json::to_vec(&json!({"type": kind, "challenge": challenge, "origin": self.origin}))
            .unwrap()
    }

    fn data(&self, flags: u8) -> Vec<u8> {
        let mut data = sha256(b"tracklet.test");
        data.push(flags);
        data.extend([0; 4]);
        data
    }

    /// What `navigator.credentials.create()` answers.
    fn make(&mut self, options: &J) -> J {
        self.user = text(&options["publicKey"]["user"]["id"]);
        // The public key is one marker byte, then the point's two halves.
        let (x, y) = self.key.public_key().as_ref()[1..].split_at(32);
        let int = |n: i64| Value::Integer(n.into());
        let cose = Value::Map(
            [
                (int(1), int(2)),
                (int(3), int(-7)),
                (int(-1), int(1)),
                (int(-2), Value::Bytes(x.to_vec())),
                (int(-3), Value::Bytes(y.to_vec())),
            ]
            .into(),
        );
        let mut data = self.data(PRESENT | VERIFIED | WITH_KEY);
        data.extend([0; 16]);
        data.extend((self.id.len() as u16).to_be_bytes());
        data.extend(&self.id);
        data.extend(serde_cbor_2::to_vec(&cose).unwrap());
        let name = |s: &str| Value::Text(s.into());
        let object = Value::Map(
            [
                (name("fmt"), name("none")),
                (name("attStmt"), Value::Map(Default::default())),
                (name("authData"), Value::Bytes(data)),
            ]
            .into(),
        );
        json!({
            "id": B64.encode(&self.id), "rawId": B64.encode(&self.id), "type": "public-key",
            "response": {
                "attestationObject": B64.encode(serde_cbor_2::to_vec(&object).unwrap()),
                "clientDataJSON": B64.encode(self.client("webauthn.create", options)),
            },
        })
    }

    /// What `navigator.credentials.get()` answers.
    fn sign(&self, options: &J, flags: u8) -> J {
        let data = self.data(flags);
        let client = self.client("webauthn.get", options);
        let signed = [data.clone(), sha256(&client)].concat();
        let signature = self.key.sign(&SystemRandom::new(), &signed).unwrap();
        json!({
            "id": B64.encode(&self.id), "rawId": B64.encode(&self.id), "type": "public-key",
            "response": {
                "authenticatorData": B64.encode(&data),
                "clientDataJSON": B64.encode(&client),
                "signature": B64.encode(signature.as_ref()),
                "userHandle": self.user,
            },
        })
    }
}

/// The server's question and the body that would add `device`'s key in answer.
async fn offer(srv: &Srv, token: &str, device: &mut Device) -> J {
    let (status, asked) = web(srv, Method::POST, "/passkeys/options", Some(token), None).await;
    assert_eq!(status, 200, "{asked}");
    let credential = device.make(&asked["options"]);
    json!({ "question": asked["question"], "credential": credential, "name": "My key" })
}

async fn add(srv: &Srv, token: &str, body: J) -> (u16, J) {
    web(srv, Method::POST, "/passkeys", Some(token), Some(body)).await
}

async fn sign_in_question(srv: &Srv) -> J {
    let (status, asked) = web(srv, Method::POST, "/auth/passkey/options", None, None).await;
    assert_eq!(status, 200, "{asked}");
    asked
}

async fn answer(srv: &Srv, asked: &J, credential: J) -> (u16, J) {
    let body = json!({ "question": asked["question"], "credential": credential, "device": "New" });
    web(srv, Method::POST, "/auth/passkey/verify", None, Some(body)).await
}

async fn sign_in(srv: &Srv, device: &Device) -> (u16, J) {
    let asked = sign_in_question(srv).await;
    let credential = device.sign(&asked["options"], PRESENT | VERIFIED);
    answer(srv, &asked, credential).await
}

async fn status_of(srv: &Srv, token: &str) -> u16 {
    web(srv, Method::GET, "/session", Some(token), None).await.0
}

fn at_site(pool: PgPool) -> impl Future<Output = (Srv, Mailbox)> {
    server(pool, |c| {
        c.public_url = SITE.into();
        c.android_apps = vec![("app.test".into(), vec![vec!["AB"; 32].join(":")])];
    })
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_passkey_signs_in_and_removing_it_ends_what_it_opened(pool: PgPool) {
    let (srv, mail) = at_site(pool.clone()).await;
    let ada = phone(&srv, &mail, "ada@key.test").await;
    let mut device = Device::new();
    let body = offer(&srv, &ada, &mut device).await;
    let (status, added) = add(&srv, &ada, body).await;
    assert_eq!(status, 200, "{added}");
    assert!(mail.next().await.body.contains("My key"));

    let (status, session) = sign_in(&srv, &device).await;
    assert_eq!(status, 200, "{session}");
    assert_eq!(session["account"]["email"], "ada@key.test");
    let by_key = text(&session["token"]);
    assert_eq!(status_of(&srv, &by_key).await, 200);

    let one = format!("/passkeys/{}", text(&added["id"]));
    let name = json!({ "name": "Laptop" });
    let (status, _) = web(&srv, Method::PATCH, &one, Some(&ada), Some(name)).await;
    assert_eq!(status, 200);
    let (_, listed) = web(&srv, Method::GET, "/passkeys", Some(&ada), None).await;
    assert_eq!(listed["passkeys"][0]["name"], "Laptop");
    assert!(listed["passkeys"][0]["used_at"].is_i64(), "{listed}");

    let other = phone(&srv, &mail, "eve@key.test").await;
    let (status, _) = web(&srv, Method::DELETE, &one, Some(&other), None).await;
    assert_eq!(status, 404);
    let (status, _) = web(&srv, Method::DELETE, &one, Some(&ada), None).await;
    assert_eq!(status, 200);
    assert!(mail.next().await.body.contains("Laptop"));
    assert_eq!(status_of(&srv, &by_key).await, 401);
    assert_eq!(status_of(&srv, &ada).await, 200);
    assert_eq!(sign_in(&srv, &device).await.0, 400);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_answer_is_checked_and_used_once(pool: PgPool) {
    let (srv, mail) = at_site(pool.clone()).await;
    let ada = phone(&srv, &mail, "ada@key.test").await;
    let mut device = Device::new();
    let body = offer(&srv, &ada, &mut device).await;
    assert_eq!(add(&srv, &ada, body.clone()).await.0, 200);
    mail.next().await;
    assert_eq!(add(&srv, &ada, body).await.0, 400, "the question is spent");

    let asked = sign_in_question(&srv).await;
    let good = device.sign(&asked["options"], PRESENT | VERIFIED);
    assert_eq!(answer(&srv, &asked, good.clone()).await.0, 200);
    assert_eq!(answer(&srv, &asked, good).await.0, 400, "replayed");

    let asked = sign_in_question(&srv).await;
    let unverified = device.sign(&asked["options"], PRESENT);
    assert_eq!(answer(&srv, &asked, unverified).await.0, 400);

    let asked = sign_in_question(&srv).await;
    let late = device.sign(&asked["options"], PRESENT | VERIFIED);
    sqlx::query("UPDATE auth_challenges SET expires_at = now() - interval '1 second'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(answer(&srv, &asked, late).await.0, 400, "expired");

    device.origin = "https://other.test".into();
    assert_eq!(sign_in(&srv, &device).await.0, 400);
    device.origin = android();
    assert_eq!(sign_in(&srv, &device).await.0, 200, "the Android app");

    device.origin = SITE.into();
    let eve = phone(&srv, &mail, "eve@key.test").await;
    let mut hers = Device::new();
    let body = offer(&srv, &eve, &mut hers).await;
    assert_eq!(add(&srv, &eve, body).await.0, 200);
    device.user = hers.user.clone();
    assert_eq!(sign_in(&srv, &device).await.0, 400, "another account's");
}

#[sqlx::test(migrations = "../../migrations")]
async fn adding_a_passkey_takes_a_person_who_signed_in_just_now(pool: PgPool) {
    let (srv, mail) = at_site(pool.clone()).await;
    let ada = phone(&srv, &mail, "ada@key.test").await;
    let eve = phone(&srv, &mail, "eve@key.test").await;
    let mut device = Device::new();

    let asked_by_ada = offer(&srv, &ada, &mut device).await;
    assert_eq!(add(&srv, &eve, asked_by_ada).await.0, 400);

    sqlx::query("UPDATE api_tokens SET authed_at = now() - interval '11 minutes'")
        .execute(&pool)
        .await
        .unwrap();
    let (status, _) = web(&srv, Method::POST, "/passkeys/options", Some(&ada), None).await;
    assert_eq!(status, 403);
    let (status, listed) = web(&srv, Method::GET, "/passkeys", Some(&ada), None).await;
    assert_eq!((status, &listed["can_add"]), (200, &json!(false)));

    sqlx::query("UPDATE api_tokens SET kind = 'personal'")
        .execute(&pool)
        .await
        .unwrap();
    let (status, _) = web(&srv, Method::GET, "/passkeys", Some(&ada), None).await;
    assert_eq!(status, 401, "an API key manages no passkey");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_passkey_sign_in_uses_up_the_sign_in_mails_waiting(pool: PgPool) {
    let (srv, mail) = at_site(pool.clone()).await;
    let ada = phone(&srv, &mail, "ada@key.test").await;
    let mut device = Device::new();
    let body = offer(&srv, &ada, &mut device).await;
    assert_eq!(add(&srv, &ada, body).await.0, 200);
    mail.next().await;

    let body = json!({ "email": "ada@key.test", "app": "ios" });
    let (status, _) = web(&srv, Method::POST, "/auth/email", None, Some(body)).await;
    assert_eq!(status, 200);
    let code = mail.next().await.code();

    assert_eq!(sign_in(&srv, &device).await.0, 200);
    let body = json!({ "email": "ada@key.test", "code": code, "device": "Phone" });
    let (status, _) = web(&srv, Method::POST, "/auth/verify", None, Some(body)).await;
    assert_eq!(status, 400, "the code asked before is used up");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_passkey_does_not_let_the_review_account_in_from_elsewhere(pool: PgPool) {
    // The key is made while the address is an ordinary one, with two workspaces.
    let (srv, mail) = at_site(pool.clone()).await;
    srv.request_link("review@store.test").await;
    let sent = mail.next().await;
    let (_, session) = srv.verify_code("review@store.test", &sent.code()).await;
    let owner = text(&session["session_token"]);
    for slug in ["review-demo", "real"] {
        let new = json!({ "name": slug, "slug": slug, "team_name": "Team", "team_key": "TEA" });
        let (status, made) = srv
            .call(Method::POST, "/workspaces", Some(&owner), Some(new))
            .await;
        assert_eq!(status, 200, "{made}");
    }
    let token = phone(&srv, &mail, "review@store.test").await;
    let mut device = Device::new();
    let body = offer(&srv, &token, &mut device).await;
    assert_eq!(add(&srv, &token, body).await.0, 200);

    let (srv, _mail) = server(pool.clone(), |c| {
        c.public_url = SITE.into();
        c.review = Some(ReviewConfig {
            email: "review@store.test".into(),
            code: "481920".into(),
            workspace: "review-demo".into(),
        });
    })
    .await;
    assert_eq!(sign_in(&srv, &device).await.0, 403);
}

#[sqlx::test(migrations = "../../migrations")]
async fn renaming_or_removing_takes_a_person_who_signed_in_just_now(pool: PgPool) {
    let (srv, mail) = at_site(pool.clone()).await;
    let ada = phone(&srv, &mail, "ada@key.test").await;
    let mut device = Device::new();
    let body = offer(&srv, &ada, &mut device).await;
    let (status, added) = add(&srv, &ada, body).await;
    assert_eq!(status, 200, "{added}");
    let one = format!("/passkeys/{}", text(&added["id"]));

    sqlx::query("UPDATE api_tokens SET authed_at = now() - interval '11 minutes'")
        .execute(&pool)
        .await
        .unwrap();
    let name = json!({ "name": "Laptop" });
    let (status, _) = web(&srv, Method::PATCH, &one, Some(&ada), Some(name)).await;
    assert_eq!(status, 403);
    let (status, _) = web(&srv, Method::DELETE, &one, Some(&ada), None).await;
    assert_eq!(status, 403);
    let (_, listed) = web(&srv, Method::GET, "/passkeys", Some(&ada), None).await;
    assert_eq!(listed["passkeys"][0]["name"], "My key", "{listed}");
    assert_eq!(
        sign_in(&srv, &device).await.0,
        200,
        "the key is still there"
    );
}

const ANDROID: [u8; 32] = [0xab; 32];

fn android() -> String {
    format!("android:apk-key-hash:{}", B64.encode(ANDROID))
}

/// Make `device` the restore key of the app signed in with `token`.
async fn keep_restore_key(srv: &Srv, token: &str, device: &mut Device) -> u16 {
    let path = "/restore-keys/options";
    let (status, asked) = web(srv, Method::POST, path, Some(token), None).await;
    if status != 200 {
        return status;
    }
    let credential = device.make(&asked["options"]);
    let body = json!({ "question": asked["question"], "credential": credential });
    web(srv, Method::POST, "/restore-keys", Some(token), Some(body))
        .await
        .0
}

/// The new phone: it has the key and answers without anyone touching it.
async fn restore_with(srv: &Srv, device: &Device) -> (u16, J) {
    let path = "/auth/restore/options";
    let (status, asked) = web(srv, Method::POST, path, None, None).await;
    assert_eq!(status, 200, "{asked}");
    let credential = device.sign(&asked["options"], PRESENT);
    let body = json!({ "question": asked["question"], "credential": credential, "device": "Next" });
    web(srv, Method::POST, "/auth/restore/verify", None, Some(body)).await
}

async fn sign_out(srv: &Srv, token: &str) {
    let (status, _) = web(srv, Method::POST, "/auth/sign-out", Some(token), None).await;
    assert_eq!(status, 200);
}

fn android_device() -> Device {
    let mut device = Device::new();
    device.origin = android();
    device
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_restore_key_brings_the_app_back_until_its_device_signs_out(pool: PgPool) {
    let (srv, mail) = at_site(pool.clone()).await;
    let ada = phone(&srv, &mail, "ada@key.test").await;
    let mut device = android_device();
    assert_eq!(keep_restore_key(&srv, &ada, &mut device).await, 200);

    let body = json!({ "email": "ada@key.test", "app": "ios" });
    let (status, _) = web(&srv, Method::POST, "/auth/email", None, Some(body)).await;
    assert_eq!(status, 200);
    let code = mail.next().await.code();

    let (status, session) = restore_with(&srv, &device).await;
    assert_eq!(status, 200, "{session}");
    assert_eq!(session["account"]["email"], "ada@key.test");
    let body = json!({ "email": "ada@key.test", "code": code, "device": "Phone" });
    let (status, _) = web(&srv, Method::POST, "/auth/verify", None, Some(body)).await;
    assert_eq!(status, 400, "the code asked before is used up");
    let next = text(&session["token"]);
    let (status, _) = web(&srv, Method::POST, "/passkeys/options", Some(&next), None).await;
    assert_eq!(status, 403, "nobody showed who they are");
    assert_eq!(sign_in(&srv, &device).await.0, 400, "it is not a passkey");

    // The new phone makes a key of its own; the old one's stays with the old one.
    let mut fresh = android_device();
    assert_eq!(keep_restore_key(&srv, &next, &mut fresh).await, 200);
    sign_out(&srv, &ada).await;
    assert_eq!(restore_with(&srv, &device).await.0, 400);
    assert_eq!(status_of(&srv, &next).await, 200);
    assert_eq!(restore_with(&srv, &fresh).await.0, 200);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_restore_key_is_for_the_app_and_goes_with_its_passkey(pool: PgPool) {
    let (srv, mail) = at_site(pool.clone()).await;
    let ada = phone(&srv, &mail, "ada@key.test").await;
    let mut passkey = Device::new();
    let body = offer(&srv, &ada, &mut passkey).await;
    let (status, added) = add(&srv, &ada, body).await;
    assert_eq!(status, 200, "{added}");
    assert_eq!(
        restore_with(&srv, &passkey).await.0,
        400,
        "not a restore key"
    );

    let (_, session) = sign_in(&srv, &passkey).await;
    let by_key = text(&session["token"]);
    let mut device = android_device();
    assert_eq!(keep_restore_key(&srv, &by_key, &mut device).await, 200);
    device.origin = SITE.into();
    assert_eq!(restore_with(&srv, &device).await.0, 400, "a web page");
    device.origin = android();
    let (status, restored) = restore_with(&srv, &device).await;
    assert_eq!(status, 200, "{restored}");
    let restored = text(&restored["token"]);
    let mut after = android_device();
    assert_eq!(keep_restore_key(&srv, &restored, &mut after).await, 200);

    let one = format!("/passkeys/{}", text(&added["id"]));
    let (status, _) = web(&srv, Method::DELETE, &one, Some(&ada), None).await;
    assert_eq!(status, 200);
    for token in [&by_key, &restored] {
        assert_eq!(status_of(&srv, token).await, 401);
    }
    assert_eq!(restore_with(&srv, &device).await.0, 400);
    assert_eq!(restore_with(&srv, &after).await.0, 400);
}

#[sqlx::test(migrations = "../../migrations")]
async fn restore_keys_are_made_fresh_replaced_and_dropped(pool: PgPool) {
    let (srv, mail) = at_site(pool.clone()).await;
    let ada = phone(&srv, &mail, "ada@key.test").await;
    let kept = "SELECT count(*) FROM credentials WHERE kind = 'restore'";
    let count = || sqlx::query_scalar::<_, i64>(kept).fetch_one(&pool);
    let mut device = android_device();
    assert_eq!(keep_restore_key(&srv, &ada, &mut device).await, 200);
    assert_eq!(
        keep_restore_key(&srv, &ada, &mut android_device()).await,
        200
    );
    assert_eq!(count().await.unwrap(), 1, "the second replaced the first");

    sqlx::query("UPDATE api_tokens SET authed_at = now() - interval '11 minutes'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(keep_restore_key(&srv, &ada, &mut device).await, 403);

    sqlx::query("UPDATE credentials SET created_at = now() - interval '181 days'")
        .execute(&pool)
        .await
        .unwrap();
    server::passkeys::prune(&pool).await.unwrap();
    assert_eq!(count().await.unwrap(), 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_restore_key_does_not_skip_the_second_step(pool: PgPool) {
    let (srv, mail) = server(pool.clone(), |c| {
        c.public_url = SITE.into();
        c.android_apps = vec![("app.test".into(), vec![vec!["AB"; 32].join(":")])];
        c.vault_keys = Some(VaultKeys::parse(second_factor::KEY).unwrap());
    })
    .await;
    let ada = phone(&srv, &mail, "ada@key.test").await;
    let mut device = android_device();
    assert_eq!(keep_restore_key(&srv, &ada, &mut device).await, 200);
    second_factor::turn_on(&srv, &ada).await;

    let (status, refused) = restore_with(&srv, &device).await;
    assert_eq!(status, 403, "{refused}");
    assert!(refused["token"].is_null());
}
