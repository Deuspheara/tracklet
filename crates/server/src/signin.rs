//! Email sign-in: request a code and link, redeem either once, preview a link, sign out.
//!
//! A request stores one row with the hashes of a long link token and a short code. Rules:
//! single use, 15 minute expiry, at most `MAX_ATTEMPTS` guesses per code, limits per address
//! and per email (`throttle`), and the same answer whether or not the address has an account.
//!
//! The code's form depends on who asks (`Requester`). Phones and browsers get six digits, which
//! their keyboards offer straight from the mail; six digits are only 20 bits, so guesses of that
//! form are also counted per address over a whole day. The desktop app takes eight characters.
//! A mail has a purpose (`magic_links.purpose`): signing in, or confirming that the signed-in
//! person deletes their account (`request_erase_code`, a code and no link). Neither is accepted
//! for the other.
//! An account with two-step verification is asked a second code (`second_factor`).
//! Owns: the `/auth/magic-link`, `/auth/verify`, `/auth/second-factor`, `/auth/peek` and `/auth/sign-out` routes,
//! `request_erase_code`, `redeem_erase_code`, `prune`. Depends on: `auth` (accounts, sessions), `mail`, `throttle`, `review` (the one
//! address that has a fixed code instead of mails).
mod send;
mod store;

use crate::{
    auth::{account_for_email, normalize_email, start_session},
    error::*,
    i18n::Lang,
    mail, review, second_factor,
    state::*,
    throttle::{self, ClientIp},
};
use axum::{
    Json, Router,
    extract::State,
    http::HeaderMap,
    response::{IntoResponse, Response},
    routing::post,
};
use serde::Deserialize;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use uuid::Uuid;

/// Minutes a code and link stay valid.
pub const EXPIRY_MINUTES: i64 = 15;
/// Guesses a code survives. The link of the same mail keeps working.
pub const MAX_ATTEMPTS: i16 = 5;
/// Mails of one address that stay redeemable (a late delivery still works).
const LIVE_PER_EMAIL: i64 = 3;
/// 32 characters without the confusable 0/O and 1/I: 8 of them are 40 bits.
const ALPHABET: &[u8; 32] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
const CODE_LEN: usize = 8;
/// Length of the code phones and browsers get.
const DIGITS: usize = 6;
const DAY_SECS: u32 = 24 * 60 * 60;
/// `magic_links.purpose` of a mail that signs in.
const SIGN_IN: &str = "sign_in";
/// `magic_links.purpose` of a code that confirms deleting the signed-in account (TRK-172).
const ERASE: &str = "erase";

/// Which app asks for a sign-in mail: it decides the code's form, the wording of the mail and
/// where its link leads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Requester {
    /// The desktop app, which names itself in no way.
    #[default]
    Desktop,
    Web,
    Ios,
    Android,
}

impl Requester {
    /// From the `client` field of a request; anything unknown is the desktop app.
    pub fn parse(client: Option<&str>) -> Requester {
        match client {
            Some("web") => Requester::Web,
            Some("ios") => Requester::Ios,
            Some("android") => Requester::Android,
            _ => Requester::Desktop,
        }
    }

    pub fn is_phone(self) -> bool {
        matches!(self, Requester::Ios | Requester::Android)
    }

    fn takes_digits(self) -> bool {
        self != Requester::Desktop
    }
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/auth/magic-link", post(request_link))
        .route("/auth/verify", post(verify))
        .route("/auth/second-factor", post(second_step))
        .route("/auth/peek", post(peek))
        .route("/auth/sign-out", post(sign_out))
}

/// A new code, as shown to people: `481927` for phones and browsers, `ABCD-EFGH` for the
/// desktop app.
fn new_code(requester: Requester) -> String {
    // The first 6 bytes of a v4 uuid are random.
    let id = Uuid::new_v4();
    if requester.takes_digits() {
        // 48 random bits over a million leave no bias worth the name.
        let bits = id.as_bytes()[..6]
            .iter()
            .fold(0u64, |acc, b| (acc << 8) | u64::from(*b));
        return format!("{:0DIGITS$}", bits % 10u64.pow(DIGITS as u32));
    }
    // 40 of them make the eight characters, 5 each.
    let bits = id.as_bytes()[..5]
        .iter()
        .fold(0u64, |acc, b| (acc << 8) | u64::from(*b));
    let mut out: String = (0..CODE_LEN)
        .map(|i| ALPHABET[((bits >> (5 * i)) & 31) as usize] as char)
        .collect();
    out.insert(CODE_LEN / 2, '-');
    out
}

/// What a person typed, without spacing and case: `None` when it cannot be a code.
fn normalize_code(typed: &str) -> Option<String> {
    let code: String = typed
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let characters = code.len() == CODE_LEN && code.bytes().all(|b| ALPHABET.contains(&b));
    (characters || is_digits(&code)).then_some(code)
}

fn is_digits(code: &str) -> bool {
    code.len() == DIGITS && code.bytes().all(|b| b.is_ascii_digit())
}

/// Codes are hashed with their address, so equal codes of two people differ in the table.
fn hash_code(email: &str, code: &str) -> Vec<u8> {
    hash_token(&format!("code:{email}:{code}"))
}

fn invalid() -> ApiError {
    ApiError::bad("invalid or expired code")
}

/// May `email` receive a sign-in mail (and so, on first use, get an account)?
async fn may_sign_in(st: &AppState, email: &str) -> ApiResult<bool> {
    let allowed = &st.cfg.signup_allowed;
    let domain = email.rsplit_once('@').map(|(_, d)| format!("@{d}"));
    if allowed.is_empty()
        || allowed
            .iter()
            .any(|a| a == email || Some(a) == domain.as_ref())
    {
        return Ok(true);
    }
    Ok(store::is_known(&st.pg, email).await?)
}

#[derive(Deserialize)]
pub(crate) struct EmailBody {
    pub(crate) email: String,
    /// `"web"`, `"ios"` or `"android"`; the desktop app sends nothing.
    #[serde(default)]
    pub(crate) client: Option<String>,
}

/// `POST /auth/magic-link`. Always answers `{"sent": true}` for a well formed address: neither the
/// answer nor its timing (the mail is sent in the background) tells whether an account exists.
pub(crate) async fn request_link(
    State(st): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Json(b): Json<EmailBody>,
) -> ApiResult<Json<J>> {
    let email = normalize_email(&b.email).ok_or_else(|| ApiError::bad("invalid email"))?;
    limit_mails(&st, &ip, &email).await?;
    // The review address has a code of its own and no mailbox.
    if review::is_address(&st, &email) {
        return Ok(Json(json!({ "sent": true })));
    }
    if !may_sign_in(&st, &email).await? {
        tracing::info!("sign-in mail withheld: address not allowed to sign up");
        return Ok(Json(json!({ "sent": true })));
    }
    let requester = Requester::parse(b.client.as_deref());
    mail_sign_in(&st, email, requester, Lang::from_headers(&headers)).await?;
    Ok(Json(json!({ "sent": true })))
}

/// The limits on asking for a sign-in mail. The address first: someone over their own limit does
/// not use up another person's.
async fn limit_mails(st: &AppState, ip: &str, email: &str) -> ApiResult<()> {
    let limits = st.cfg.auth_limits;
    throttle::allow(st, &format!("mail:ip:{ip}"), limits.mail_per_ip).await?;
    throttle::allow(
        st,
        &throttle::email_bucket("mail", email),
        limits.mail_per_email,
    )
    .await?;
    Ok(())
}

/// Store a new code and link for `email` and mail them in the background.
async fn mail_sign_in(
    st: &AppState,
    email: String,
    requester: Requester,
    lang: Lang,
) -> ApiResult<()> {
    let token = new_token("ml");
    let code = new_code(requester);
    let stored = store::Mail {
        token_hash: hash_token(&token),
        code_hash: hash_code(&email, &code.replace('-', "")),
        email: &email,
        minutes: EXPIRY_MINUTES as i32,
    };
    store::open_sign_in(&st.pg, stored, LIVE_PER_EMAIL - 1).await?;
    let message = mail::sign_in_message(
        &st.cfg.public_url,
        &code,
        &token,
        EXPIRY_MINUTES,
        requester,
        lang,
    );
    send::in_background(
        st,
        email,
        message,
        hash_token(&token),
        crate::mail_count::Kind::SignIn,
    );
    Ok(())
}

/// Either the link token, or the email address with the typed code.
#[derive(Deserialize)]
pub(crate) struct VerifyBody {
    pub(crate) token: Option<String>,
    pub(crate) email: Option<String>,
    pub(crate) code: Option<String>,
}

/// `POST /auth/verify`: spend a link or a code and start a session.
async fn verify(
    State(st): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(b): Json<VerifyBody>,
) -> ApiResult<Response> {
    let email = redeem(&st, &ip, b).await?;
    let (id, _) = account_for_email(&st, &email).await?;
    if let Some(ticket) = second_factor::challenge(&st, id).await? {
        return Ok(crate::web::second_factor::required(ticket));
    }
    Ok(start_session(&st, id, &email).await?.into_response())
}

#[derive(Deserialize)]
struct SecondStep {
    second_factor: String,
    code: String,
}

/// `POST /auth/second-factor`: the code that finishes a sign-in the account asks two steps for.
async fn second_step(
    State(st): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(b): Json<SecondStep>,
) -> ApiResult<Json<J>> {
    let id = second_factor::answer(&st, &ip, &b.second_factor, &b.code).await?;
    let email = store::email_of(&st.pg, id).await?;
    start_session(&st, id, &email).await
}

/// Spend a link or a code, within the limits per address: the email address it proves.
pub(crate) async fn redeem(st: &AppState, ip: &str, b: VerifyBody) -> ApiResult<String> {
    let limits = st.cfg.auth_limits;
    throttle::allow(st, &format!("verify:ip:{ip}"), limits.verify_per_ip).await?;
    let email = match (b.token, b.email, b.code) {
        (Some(token), ..) => spend_token(&st.pg, token.trim()).await?,
        (None, Some(email), Some(code)) => by_code(st, &email, &code).await?,
        _ => return Err(ApiError::bad("send a token, or an email and a code")),
    };
    // Signing in uses up every other sign-in mail of the address.
    store::retire_sign_ins(&st.pg, &email).await?;
    Ok(email)
}

/// What a way in that is not a sign-in mail owes the account once the person is proven: the
/// review account is held to its workspace, and the mails waiting for the address are used up.
pub(crate) async fn proven(st: &AppState, account: Uuid) -> ApiResult<()> {
    let email = store::email(&st.pg, account).await?;
    if review::is_address(st, &email) {
        review::admit(st, &email).await?;
    }
    store::retire_sign_ins(&st.pg, &email).await?;
    Ok(())
}

/// The address a typed code proves, within the limits on guessing it.
async fn by_code(st: &AppState, email: &str, code: &str) -> ApiResult<String> {
    let limits = st.cfg.auth_limits;
    let email = normalize_email(email).ok_or_else(invalid)?;
    throttle::allow(
        st,
        &throttle::email_bucket("verify", &email),
        limits.verify_per_email,
    )
    .await?;
    if normalize_code(code).is_some_and(|c| is_digits(&c)) {
        // The short window above renews all day; this one does not.
        throttle::allow_per(
            st,
            &throttle::email_bucket("digits", &email),
            limits.digit_guesses_per_day,
            DAY_SECS,
        )
        .await?;
    }
    match normalize_code(code) {
        Some(typed) if review::is_code(st, &email, &typed) => {
            review::admit(st, &email).await?;
            Ok(email)
        }
        _ => spend_code(&st.pg, &email, code, SIGN_IN).await,
    }
}

async fn spend_token(pg: &PgPool, token: &str) -> ApiResult<String> {
    store::spend_link(pg, hash_token(token))
        .await?
        .ok_or_else(invalid)
}

async fn spend_code(pg: &PgPool, email: &str, typed: &str, purpose: &str) -> ApiResult<String> {
    let code = normalize_code(typed).ok_or_else(invalid)?;
    // The attempt is counted before the code is compared: the row lock serialises concurrent
    // guesses, so no burst gets more than `MAX_ATTEMPTS` comparisons per code.
    let open = store::count_attempt(pg, email, MAX_ATTEMPTS, purpose).await?;
    let wanted = hash_code(email, &code);
    let row = open
        .iter()
        .find(|r| r.code_hash.as_deref() == Some(wanted.as_slice()))
        .ok_or_else(invalid)?;
    // Claimed once: a concurrent redemption of the same mail gets nothing.
    store::claim(pg, row.token_hash.clone())
        .await?
        .ok_or_else(invalid)
}

#[derive(Deserialize)]
pub(crate) struct PeekBody {
    pub(crate) token: String,
}

/// `POST /auth/peek`: whose sign-in link this is, without using it up. The app asks before it
/// offers to sign in, so a link someone else sent shows their address.
pub(crate) async fn peek(
    State(st): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(b): Json<PeekBody>,
) -> ApiResult<Json<J>> {
    throttle::allow(
        &st,
        &format!("verify:ip:{ip}"),
        st.cfg.auth_limits.verify_per_ip,
    )
    .await?;
    let email = store::link_email(&st.pg, hash_token(b.token.trim()))
        .await?
        .ok_or_else(invalid)?;
    Ok(Json(json!({ "email": email })))
}

/// `POST /auth/sign-out`: delete the calling session and close its connections on every replica.
async fn sign_out(State(st): State<AppState>, a: Authed) -> ApiResult<Json<J>> {
    if a.kind != "session" {
        return Err(ApiError::forbidden(
            "only interactive sessions sign out; revoke API tokens in Settings",
        ));
    }
    end_session(&st, &a).await?;
    Ok(Json(json!({ "signed_out": true })))
}

/// Delete the session behind `a` and close its connections on every replica.
pub(crate) async fn end_session(st: &AppState, a: &Authed) -> ApiResult<()> {
    end_session_of(st, a.account_id, a.token_id).await?;
    Ok(())
}

/// End one of `account`'s sessions, closing what it holds open: false when it has no such one.
pub(crate) async fn end_session_of(st: &AppState, account: Uuid, session: Uuid) -> ApiResult<bool> {
    if !store::delete_session(&st.pg, session, account).await? {
        return Ok(false);
    }
    let workspaces = store::workspaces_of(&st.pg, account).await?;
    for ws in workspaces {
        st.hub.publish_revoked(ws, session).await;
    }
    Ok(true)
}

/// Mail the signed-in person at `email` a code that confirms deleting their account. It has no
/// link: nothing in the mail does anything by being opened or followed. Only the newest such code
/// works. The review address takes its fixed code instead, and is mailed nothing.
pub(crate) async fn request_erase_code(
    st: &AppState,
    ip: &str,
    email: &str,
    lang: Lang,
) -> ApiResult<()> {
    let limits = st.cfg.auth_limits;
    throttle::allow(st, &format!("erase-mail:ip:{ip}"), limits.mail_per_ip).await?;
    throttle::allow(
        st,
        &throttle::email_bucket("erase-mail", email),
        limits.mail_per_email,
    )
    .await?;
    if review::is_address(st, email) {
        return Ok(());
    }
    // Six digits: the person is in a browser or a phone, whose keyboards offer them from the mail.
    let code = new_code(Requester::Web);
    // The row's key is a token nobody is given.
    let token_hash = hash_token(&new_token("ml"));
    let stored = store::Mail {
        token_hash: token_hash.clone(),
        code_hash: hash_code(email, &code),
        email,
        minutes: EXPIRY_MINUTES as i32,
    };
    store::open_erase(&st.pg, stored, ERASE).await?;
    let message = mail::erase_message(&st.cfg.public_url, &code, EXPIRY_MINUTES, lang);
    send::in_background(
        st,
        email.to_string(),
        message,
        token_hash,
        crate::mail_count::Kind::Erase,
    );
    Ok(())
}

/// Spend a code mailed by `request_erase_code` to `email`, within the same limits as a sign-in
/// code. A sign-in code is refused here, as a deletion code is refused at sign-in.
pub(crate) async fn redeem_erase_code(
    st: &AppState,
    ip: &str,
    email: &str,
    typed: &str,
) -> ApiResult<()> {
    let limits = st.cfg.auth_limits;
    throttle::allow(st, &format!("verify:ip:{ip}"), limits.verify_per_ip).await?;
    throttle::allow(
        st,
        &throttle::email_bucket("erase-verify", email),
        limits.verify_per_email,
    )
    .await?;
    throttle::allow_per(
        st,
        &throttle::email_bucket("digits", email),
        limits.digit_guesses_per_day,
        DAY_SECS,
    )
    .await?;
    match normalize_code(typed) {
        Some(code) if review::is_code(st, email, &code) => {}
        _ => {
            spend_code(&st.pg, email, typed, ERASE).await?;
        }
    }
    store::retire_erase_codes(&st.pg, email).await?;
    Ok(())
}

/// Delete what has expired: sign-in mails and counters older than a day, dead sessions.
pub async fn prune(pg: &PgPool) -> Result<(), sqlx::Error> {
    store::delete_expired(pg).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_use_the_alphabet_and_survive_typing() {
        let a = new_code(Requester::Desktop);
        assert_eq!(a.len(), 9);
        assert_ne!(a, new_code(Requester::Desktop));
        let bare = a.replace('-', "");
        assert_eq!(normalize_code(&a), Some(bare.clone()));
        assert_eq!(
            normalize_code(&format!(" {} ", a.to_lowercase())),
            Some(bare)
        );
    }

    #[test]
    fn phones_and_browsers_get_six_digits() {
        for requester in [Requester::Web, Requester::Ios, Requester::Android] {
            let codes: std::collections::HashSet<String> =
                (0..20).map(|_| new_code(requester)).collect();
            assert!(codes.len() > 15, "codes repeat: {codes:?}");
            for code in codes {
                assert!(is_digits(&code), "{code}");
                // Digits the desktop alphabet lacks are accepted too.
                assert_eq!(normalize_code(&code), Some(code.clone()));
            }
        }
        assert_eq!(normalize_code(" 001 923 "), Some("001923".to_string()));
    }

    #[test]
    fn an_unknown_client_is_the_desktop() {
        assert_eq!(Requester::parse(None), Requester::Desktop);
        assert_eq!(Requester::parse(Some("watch")), Requester::Desktop);
        assert_eq!(Requester::parse(Some("android")), Requester::Android);
    }

    #[test]
    fn only_whole_codes_are_compared() {
        for bad in [
            "",
            "ABCD",
            "12345",
            "1234567",
            "ABCD-EFG0",
            "ABCD-EFGHJ",
            "ml_abcdefgh",
            "ABCDEFG!",
        ] {
            assert_eq!(normalize_code(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn equal_codes_of_two_addresses_hash_differently() {
        assert_ne!(
            hash_code("a@x.test", "ABCDEFGH"),
            hash_code("b@x.test", "ABCDEFGH")
        );
    }
}
