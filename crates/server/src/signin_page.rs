//! The web pages behind emailed links: `/auth/open#<token>`, `/auth/app#<token>&code=<digits>`
//! (a phone's sign-in), `/invite#<code>` and `/open#<issue>`, and the app icon the mails show. Mail
//! clients rarely make `tracklet://` addresses clickable, so the mail points here and the page
//! offers a button that opens the app.
//!
//! Where the browser app is published beside the server (`/app/`, which the page asks for), it
//! offers that too: first for an invitation or a sign-in asked from the browser (`?from=web`),
//! second for one asked from the desktop app. A touch screen gets the browser alone.
//!
//! The secret stays in the URL fragment (never sent to the server), nothing is used up by loading
//! the page (mail scanners open links), and nothing opens without a click.
//! Owns: `routes`. Not allowed: database access.
use crate::state::AppState;
use axum::{
    Router,
    http::{HeaderName, header},
    response::IntoResponse,
    routing::get,
};
use base64::Engine as _;
use sha2::{Digest, Sha256};

const STYLE: &str = "body{font:15px/1.5 -apple-system,BlinkMacSystemFont,Segoe UI,sans-serif;\
background:#101113;color:#e6e8eb;margin:0;display:grid;place-items:center;min-height:100vh}\
main{max-width:360px;padding:24px;text-align:center}h1{font-size:20px;font-weight:500}\
p{color:#a3a9b1}a{display:inline-block;margin:6px 0;padding:11px 22px;border-radius:8px;\
background:#5459d4;color:#fff;text-decoration:none;font-weight:500}\
.actions{display:flex;flex-direction:column;align-items:center}\
a.other{background:transparent;box-shadow:inset 0 0 0 1px #3a3d45;color:#c9ccf6}\
code{display:block;word-break:break-all;user-select:all;color:#e6e8eb}[hidden]{display:none}\
img{border-radius:14px}.digits{font:600 30px/40px ui-monospace,Menlo,Consolas,monospace;\
letter-spacing:6px}";

/// Reads the fragment, checks its shape and points the buttons at the apps. Where the page names
/// a place for the browser app, it is offered only if it answers there; its link carries the secret
/// in the fragment too.
const SCRIPT: &str = "(function(){var d=document.body.dataset,s=location.hash.slice(1),\
$=function(i){return document.getElementById(i)};\
if(!new RegExp(d.pattern).test(s)){$('broken').hidden=false;return}\
var app=$('open'),c=$('code');\
app.href='tracklet://'+d.kind+'/'+s;if(c)c.textContent=s;\
if(!d.web){$('ready').hidden=false;return}\
var web=$('web'),at=new URL(d.web,location.href);\
function show(has){if(has){web.href=at.href+'#/'+d.kind+'/'+s;web.hidden=false;\
app.textContent='Open the desktop app';\
if(d.kind==='auth'&&location.search!=='?from=web'){web.className='other';web.before(app)}\
else{app.className='other'}\
if(matchMedia('(pointer: coarse)').matches){app.hidden=true;web.className=''}}$('ready').hidden=false}\
var stop=new AbortController();setTimeout(function(){stop.abort()},3000);\
fetch(at,{method:'HEAD',signal:stop.signal}).then(function(r){show(r.ok)},\
function(){show(false)})})();";

/// The phone's sign-in: the button hands the link and its code to the app (Android is asked for
/// our package alone, so no other app can take it); the code can also be typed by hand.
const APP_SCRIPT: &str = "(function(){var $=function(i){return document.getElementById(i)},\
m=/^(ml_[A-Za-z0-9_-]{1,200})&code=([0-9]{6})$/.exec(location.hash.slice(1));\
if(!m){$('broken').hidden=false;return}\
var path='auth/'+m[1]+'?code='+m[2];\
$('open').href=/Android/i.test(navigator.userAgent)\
?'intent://'+path+'#Intent;scheme=tracklet;package=app.tavren.tracklet;end':'tracklet://'+path;\
$('code').textContent=m[2];$('ready').hidden=false;\
var web=$('web'),at=new URL('../app/',location.href);\
var stop=new AbortController();setTimeout(function(){stop.abort()},3000);\
fetch(at,{method:'HEAD',signal:stop.signal}).then(function(r){if(r.ok){\
web.href=at.href+'#/auth/'+m[1];web.hidden=false}},function(){})})();";

struct Page {
    kind: &'static str,
    /// What the fragment must look like.
    pattern: &'static str,
    title: &'static str,
    /// Where the browser app would be, relative to this page; empty where it has no such link.
    web: &'static str,
    hint: &'static str,
    show_code: bool,
}

const SIGN_IN: Page = Page {
    kind: "auth",
    pattern: "^ml_[A-Za-z0-9_-]{1,200}$",
    title: "Sign in to Tracklet",
    web: "../app/",
    hint: "Only continue if you asked to sign in; Tracklet asks you to confirm. You can also \
           type the code from the email where you asked for it, for instance when the desktop \
           app is not installed on this device.",
    show_code: false,
};

const INVITE: Page = Page {
    kind: "invite",
    pattern: "^inv_[A-Za-z0-9_-]{1,200}$",
    title: "Accept your invitation",
    web: "app/",
    hint: "Sign in with the invited email address, then accept. In the desktop app you can also \
           paste this code:",
    show_code: true,
};

const ISSUE: Page = Page {
    kind: "issue",
    pattern: "^[A-Z0-9]{2,10}-[0-9]{1,9}$",
    title: "Open the issue",
    web: "",
    hint: "Nothing happens? The button needs the installed app: search for this in Tracklet:",
    show_code: true,
};

/// Where mails load the app icon from.
pub const ICON_PATH: &str = "/brand/icon.png";
const ICON: &[u8] = include_bytes!("../assets/icon.png");

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            ICON_PATH,
            get(|| async {
                (
                    [
                        (header::CONTENT_TYPE, "image/png"),
                        (header::CACHE_CONTROL, "public, max-age=86400"),
                    ],
                    ICON,
                )
            }),
        )
        .route("/auth/open", get(|| async { respond(&SIGN_IN) }))
        .route(
            crate::app_links::SIGN_IN_PATH,
            get(|| async { secured(app_html(), APP_SCRIPT) }),
        )
        .route("/invite", get(|| async { respond(&INVITE) }))
        .route("/open", get(|| async { respond(&ISSUE) }))
}

fn html(p: &Page) -> String {
    let code = if p.show_code {
        "<code id=\"code\"></code>"
    } else {
        ""
    };
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <title>{title}</title><style>{STYLE}</style></head>\
         <body data-kind=\"{kind}\" data-pattern=\"{pattern}\" data-web=\"{web}\"><main>\
         <img src=\"{ICON_PATH}\" width=\"56\" height=\"56\" alt=\"\">\
         <h1>{title}</h1><div id=\"ready\" hidden><div class=\"actions\">\
         <a id=\"web\" href=\"#\" hidden>Continue in the browser</a>\
         <a id=\"open\" href=\"#\">Open Tracklet</a></div><p>{hint}</p>{code}</div>\
         <div id=\"broken\" hidden><p>This link is incomplete. Copy the whole link from the \
         email.</p></div><noscript><p>Copy the code from the email into Tracklet.</p></noscript>\
         </main><script>{SCRIPT}</script></body></html>",
        title = p.title,
        kind = p.kind,
        pattern = p.pattern,
        web = p.web,
        hint = p.hint,
    )
}

fn sha256_source(text: &str) -> String {
    format!(
        "'sha256-{}'",
        base64::engine::general_purpose::STANDARD.encode(Sha256::digest(text.as_bytes()))
    )
}

fn app_html() -> String {
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <title>Sign in to Tracklet</title><style>{STYLE}</style></head><body><main>\
         <img src=\"{ICON_PATH}\" width=\"56\" height=\"56\" alt=\"\">\
         <h1>Sign in to Tracklet</h1><div id=\"ready\" hidden><div class=\"actions\">\
         <a id=\"open\" href=\"#\">Open Tracklet</a>\
         <a id=\"web\" class=\"other\" href=\"#\" hidden>Continue in the browser</a></div>\
         <p>Or type this code where you asked to sign in:</p>\
         <code id=\"code\" class=\"digits\"></code>\
         <p>Only continue if you asked to sign in.</p></div>\
         <div id=\"broken\" hidden><p>This link is incomplete. Copy the whole link from the \
         email.</p></div><noscript><p>Copy the code from the email into Tracklet.</p></noscript>\
         </main><script>{APP_SCRIPT}</script></body></html>"
    )
}

fn respond(p: &Page) -> impl IntoResponse + use<> {
    secured(html(p), SCRIPT)
}

/// A page that loads nothing but its own style, `script` and the icon.
fn secured(page: String, script: &str) -> impl IntoResponse + use<> {
    let policy = format!(
        "default-src 'none'; style-src {}; script-src {}; img-src 'self'; connect-src 'self'; \
         base-uri 'none'; frame-ancestors 'none'",
        sha256_source(STYLE),
        sha256_source(script)
    );
    (
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8".to_string()),
            (header::CONTENT_SECURITY_POLICY, policy),
            (header::CACHE_CONTROL, "no-store".to_string()),
            (header::REFERRER_POLICY, "no-referrer".to_string()),
            (
                HeaderName::from_static("x-content-type-options"),
                "nosniff".to_string(),
            ),
        ],
        page,
    )
}
