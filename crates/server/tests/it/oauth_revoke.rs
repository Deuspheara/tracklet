//! `POST /oauth/revoke` (RFC 7009): what it ends, and what it leaves alone.
use crate::support;

use base64::Engine as _;
use reqwest::{Method, header};
use serde_json::{Value as J, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use support::{Srv, replica, text};

const VERIFIER: &str = "a-verifier-of-enough-length-0123456789-abcdefghijk";
const REDIRECT: &str = "http://127.0.0.1/cb";

async fn form(srv: &Srv, path: &str, form: &[(&str, &str)]) -> (u16, J) {
    let url = format!("{}{path}", srv.base);
    let r = srv.http.post(url).form(form).send().await.unwrap();
    (r.status().as_u16(), r.json().await.unwrap_or(J::Null))
}

async fn register(srv: &Srv) -> String {
    let body = Some(json!({"redirect_uris": [REDIRECT]}));
    let (s, reg) = srv.call(Method::POST, "/oauth/register", None, body).await;
    assert_eq!(s, 201, "{reg}");
    text(&reg["client_id"])
}

/// A new owner connects a new app: the app's id and its token response.
async fn connect(srv: &Srv) -> (String, J) {
    let signed = srv
        .http
        .post(format!("{}/api/web/auth/dev", srv.base))
        .header("x-tracklet-web", "1")
        .json(&json!({ "email": "owner@example.test" }))
        .send()
        .await
        .unwrap();
    let cookie = signed.headers()[header::SET_COOKIE].to_str().unwrap();
    let cookie = cookie.split(';').next().unwrap().to_string();
    let session = cookie.split_once('=').unwrap().1.to_string();
    let body = Some(json!({"name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG"}));
    let (s, made) = srv
        .call(Method::POST, "/workspaces", Some(&session), body)
        .await;
    assert_eq!(s, 200, "{made}");

    let client = register(srv).await;
    let digest = Sha256::digest(VERIFIER.as_bytes());
    let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest);
    let sent = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap()
        .get(format!("{}/oauth/authorize", srv.base))
        .query(&[
            ("response_type", "code"),
            ("client_id", &client),
            ("redirect_uri", REDIRECT),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
            ("scope", "read write"),
        ])
        .send()
        .await
        .unwrap();
    let to = sent.headers()[header::LOCATION].to_str().unwrap();
    let request = to.split_once("?request=").unwrap().1;
    let agreed: J = srv
        .http
        .post(format!(
            "{}/api/web/oauth/requests/{request}/approve",
            srv.base
        ))
        .header(header::COOKIE, &cookie)
        .header("x-tracklet-web", "1")
        .json(&json!({ "workspace_id": made["id"] }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let back = url::Url::parse(&text(&agreed["redirect_to"])).unwrap();
    let code = back.query_pairs().find(|(k, _)| k == "code").unwrap().1;
    let (s, tokens) = form(
        srv,
        "/oauth/token",
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", REDIRECT),
            ("code_verifier", VERIFIER),
            ("client_id", &client),
        ],
    )
    .await;
    assert_eq!(s, 200, "{tokens}");
    (client, tokens)
}

async fn reads(srv: &Srv, access: &str) -> u16 {
    srv.call(Method::GET, "/api/v1/teams", Some(access), None)
        .await
        .0
}

#[sqlx::test(migrations = "../../migrations")]
async fn revoking_ends_only_the_callers_own_token(pool: PgPool) {
    let srv = replica(pool, |c| {
        c.dev_auth = true;
        c.secret_key = Some("s".repeat(32));
    })
    .await;
    let (client, tokens) = connect(&srv).await;
    let access = text(&tokens["access_token"]);
    let refresh = text(&tokens["refresh_token"]);
    let other = register(&srv).await;
    let revoke = async |who: &str, token: &str| {
        let body = [("client_id", who), ("token", token)];
        form(&srv, "/oauth/revoke", &body).await.0
    };

    let (s, said) = form(&srv, "/oauth/revoke", &[("client_id", &client)]).await;
    assert_eq!((s, &said["error"]), (400, &json!("invalid_request")));
    // Unknown, or another app's: answered 200, nothing ends.
    assert_eq!(revoke(&client, "tla_unknown").await, 200);
    assert_eq!(revoke(&other, &access).await, 200);
    assert_eq!(revoke(&other, &refresh).await, 200);
    assert_eq!(reads(&srv, &access).await, 200);

    // An access token ends alone: its refresh token still works.
    assert_eq!(revoke(&client, &access).await, 200);
    assert_eq!(reads(&srv, &access).await, 401);
    let again = |token: String| {
        [
            ("grant_type", "refresh_token".to_string()),
            ("refresh_token", token),
            ("client_id", client.clone()),
        ]
    };
    let renew = async |token: String| {
        let body = again(token);
        let body = body.each_ref().map(|(k, v)| (*k, v.as_str()));
        form(&srv, "/oauth/token", &body).await
    };
    let (s, next) = renew(refresh).await;
    assert_eq!(s, 200, "{next}");

    // A refresh token ends its family.
    let access = text(&next["access_token"]);
    let refresh = text(&next["refresh_token"]);
    assert_eq!(revoke(&client, &refresh).await, 200);
    assert_eq!(reads(&srv, &access).await, 401);
    let (s, said) = renew(refresh).await;
    assert_eq!((s, &said["error"]), (400, &json!("invalid_grant")));
}
