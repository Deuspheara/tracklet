//! The pages anyone may read, which the app stores ask for: `/privacy`, `/support`,
//! `/account-deletion` and `/terms`.
//!
//! They speak for whoever runs the server, who is reached at `SUPPORT_EMAIL`; without it there is
//! nobody to name and the pages only say they are not published. What they state is what this
//! program does: a change to what is kept, sent or erased is made here too.
//! Owns: `routes`. Not allowed: database access.
use crate::{config::Config, state::AppState};
use axum::{
    Router,
    extract::State,
    http::{HeaderName, StatusCode, header},
    response::IntoResponse,
    routing::get,
};
use base64::Engine as _;
use sha2::{Digest, Sha256};

/// When the wording below last changed.
const UPDATED: &str = "18 December 2026";
/// How long the log of changes keeps what it recorded.
// PLACEHOLDER (TRK-172): the period is the operator's to set (Quentin). Until then the page says
// only that it is shortened, as before; put the number of days here when it is decided.
const CHANGE_LOG_KEPT: &str = "The log of changes keeps what it recorded until it is shortened.";
/// Added to the privacy page of a server whose members can ask an agent to act.
const AGENT_KEPT: &str = "<li>What you asked an agent run to do, its messages and its final \
answer, deleted after 90 days, or, while their conversation goes on, 90 days after the last \
request made in it.</li>";
/// Said of every server: a member\u{2019}s own key lets a tool act without a model set up here.
const ACTIONS_KEPT: &str = "<li>What agents and connected tools did for you (each action, with what it was \
given and what it returned, and who approved it), deleted after a year, or later while its \
conversation is in use. Where an action created an issue or a comment, or changed an issue, who \
did it and who approved it stay with that issue's history.</li>";
const AGENT_SENT: &str = "<li>If a member asks the agent to do something, or an event starts a \
run, the request and what the agent reads to do it (such as issues and comments, documents, \
projects, members\u{2019} names, and the titles and descriptions of pull requests) are sent to \
Anthropic, which runs the model. Members\u{2019} email addresses are removed from what the agent\u{2019}s \
workspace tools answer; an address written in a text it reads is sent with that text.</li>";
/// Said only of what this server is set up to do.
const MAIL_IN_KEPT: &str = "<li>For mail sent to the server: for 30 days, what became of each \
one, with a fingerprint of the mail but neither the mail nor its sender; and for up to 90 days, \
what lets you reply to a notification mail.</li>";
const MAIL_IN_SENT: &str = "<li>A mail to a team\u{2019}s address, or a reply to a notification, \
passes through the mail provider that receives it, which hands it to the server to make an issue \
or a comment.</li>";
const SLACK_KEPT: &str = "<li>If you link your Slack account, your name and identifier there.</li>";
const SLACK_SENT: &str = "<li>Notifications you choose to get in Slack, and what you ask for or \
link to there, are sent to Slack.</li>";
const NEWS_SENT: &str = "<li>A team\u{2019}s news is posted to the Slack or Microsoft Teams channels \
chosen for it.</li>";
const PREVIEWS_SENT: &str = "<li>A link to Figma, Loom, YouTube, Vimeo or Miro is sent by the \
server to that provider to get its title and thumbnail. The server keeps the answer with the \
workspace.</li>";
const SERVER_REPORTS: &str = "<li>The server\u{2019}s own error reports go to Sentry; email and \
network addresses, keys and quoted text are masked first.</li>";
const WEB_REPORTS: &str = "<li>The browser app\u{2019}s error reports go to Sentry through this \
server; email addresses, keys and quoted text are masked first.</li>";
const VAULT: &str = " The keys that let the server read connected services are stored encrypted.";
/// Said only where something is sold.
const PAYING: &str = "<li>If you pay for the plan or for credits, you do so on pages of \
Stripe, which takes your payment details; this server never sees them. The first time you pay for \
yourself, it gives Stripe your email address to fill in that page; it does not for a team plan. \
It keeps Stripe\u{2019}s reference to you, what you pay for and what you have left.</li>";
/// Added to the deletion page where something is sold.
const PLAN_CANCELLED: &str = "<li>A paid plan: it is cancelled, without a refund for the rest of \
the period. Stripe keeps its own records of past payments.</li>";
const STYLE: &str = "body{font:16px/1.6 -apple-system,BlinkMacSystemFont,Segoe UI,sans-serif;\
margin:0;padding:32px 20px 64px;background:#fff;color:#1c1d21}main{max-width:640px;margin:0 auto}\
h1{font-size:26px;line-height:1.25}h2{font-size:18px;margin-top:32px}\
h3{font-size:15px;margin-top:24px}code{overflow-wrap:anywhere}a{color:#4a4fc4}\
p.small{color:#62666d;font-size:14px}\
@media (prefers-color-scheme:dark){body{background:#101113;color:#e6e8eb}a{color:#a5a9f5}\
p.small{color:#a3a9b1}}";

#[derive(Clone, Copy)]
enum Page {
    Privacy,
    Support,
    Deletion,
    Terms,
}

pub fn routes() -> Router<AppState> {
    let page =
        |page: Page| get(move |State(st): State<AppState>| async move { serve(&st.cfg, page) });
    Router::new()
        .route("/privacy", page(Page::Privacy))
        .route("/support", page(Page::Support))
        .route("/account-deletion", page(Page::Deletion))
        .route("/terms", page(Page::Terms))
}

pub(crate) fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Who runs the server, as the pages name and reach them.
struct Operator {
    name: String,
    mail: String,
    host: String,
}

fn serve(cfg: &Config, page: Page) -> impl IntoResponse + use<> {
    let Some(mail) = &cfg.support_email else {
        let body = "<p>Whoever runs this server has not published this page.</p>";
        return respond(StatusCode::NOT_FOUND, "Not published", body);
    };
    let host = cfg.public_url.split("://").last().unwrap_or_default();
    let operator = Operator {
        name: cfg.operator_name.as_deref().map_or_else(
            || "The person or organisation who runs this server".into(),
            escaped,
        ),
        mail: escaped(mail),
        host: escaped(host.trim_end_matches('/')),
    };
    let (title, body) = match page {
        Page::Privacy => ("Privacy policy", privacy(cfg, &operator)),
        Page::Support => ("Help and support", support(&operator)),
        Page::Deletion => ("Deleting your account", deletion(cfg, &operator)),
        Page::Terms => ("Terms of use", terms(&operator)),
    };
    respond(StatusCode::OK, title, &body)
}

fn contact(operator: &Operator) -> String {
    let mail = &operator.mail;
    format!("<a href=\"mailto:{mail}\">{mail}</a>")
}

fn backups(cfg: &Config) -> String {
    match cfg.backup_keep_days {
        Some(days) => format!(
            "Backups made by the server are deleted after {days} days, except that the latest few are \
             kept; a copy kept elsewhere by whoever runs the server may last longer."
        ),
        None => "Backups of the server may hold it for longer, until they are deleted.".into(),
    }
}

fn only_if(on: bool, text: &'static str) -> &'static str {
    if on { text } else { "" }
}

fn privacy(cfg: &Config, operator: &Operator) -> String {
    let Operator { name, host, .. } = operator;
    let contact = contact(operator);
    let retention = cfg.retention_days;
    let backups = backups(cfg);
    // Said only where it happens.
    let copies = cfg.offsite_provider.as_deref().map_or_else(String::new, |provider| {
        format!(
            "<li>Encrypted copies of the server's backups are stored with {}, which cannot read \
them.</li>",
            escaped(provider.trim())
        )
    });
    let front = cfg
        .front_provider
        .as_deref()
        .map_or_else(String::new, |provider| {
            format!(
                "<li>Traffic to this server passes through {}, a service in front of it that can \
read it on the way.</li>",
                escaped(provider.trim())
            )
        });
    let ai = cfg.model.is_some();
    let (kept, sent) = (only_if(ai, AGENT_KEPT), only_if(ai, AGENT_SENT));
    let mail_in = cfg.inbound_mail.is_some();
    let (mail_kept, mail_sent) = (
        only_if(mail_in, MAIL_IN_KEPT),
        only_if(mail_in, MAIL_IN_SENT),
    );
    // Only Slack links people; Teams gets a team's news and nothing about one person.
    let slack = cfg.slack.is_some();
    let (slack_kept, slack_sent) = (only_if(slack, SLACK_KEPT), only_if(slack, SLACK_SENT));
    let news = only_if(slack || cfg.teams.is_some(), NEWS_SENT);
    let previews = only_if(cfg.link_previews, PREVIEWS_SENT);
    let server_reports = only_if(cfg.error_reports.is_some(), SERVER_REPORTS);
    let web_reports = only_if(cfg.web_dsn.is_some(), WEB_REPORTS);
    let vault = only_if(cfg.vault_keys.is_some(), VAULT);
    let second = only_if(
        cfg.smtp_fallback.is_some(),
        " (or a second one, when the first fails)",
    );
    let paying = only_if(
        matches!(cfg.billing, crate::billing::BillingConfig::Stripe(_)),
        PAYING,
    );
    format!(
        "<p>Tracklet is a tool for planning work. This policy covers the Tracklet server at \
{host} and the desktop, browser and phone apps when they are signed in to it. {name} decides what \
this server holds and answers for it: {contact}.</p>\
<h2>What the server keeps</h2><ul>\
<li>Your email address and name, to sign you in and to show who did what.</li>\
<li>What you and others write or attach in your workspaces: issues, comments, documents, \
projects, files and photos, and the history of changes to them.</li>\
<li>Your signed-in devices (their name and when they were last used) and the keys you make for \
other tools.</li>\
<li>If you turn notifications on, the token Apple or Google gives your phone, and what you chose \
to be told.</li>\
<li>To slow down guessing at sign-in codes, counts of attempts by network address and by email \
address, removed within two days. Sign-in codes are kept as hashes and expire after 15 minutes.\
</li>\
<li>The list of people you block.</li>\
<li>If you report content, the report, the reported text and who sent it, for up to 12 months.\
</li>\
<li>An invitation nobody accepted, deleted 30 days after it expires.</li>\
<li>Which agent or connected tool made a change, and who approved it where approval was asked.\
</li>\
<li>If mail to your address bounced or was reported as spam, the address, so that no more \
notification mail goes to it.</li>\
<li>The server\u{2019}s technical logs, which can name accounts and network addresses.</li>\
{kept}{ACTIONS_KEPT}{mail_kept}{slack_kept}</ul>\
<h2>Who sees it</h2><p>Members of a workspace see what is in it, within the teams they may read. \
Tools that a member connects with a key can read what that key allows. Whoever runs the server can \
read what it holds. Nothing is sold, and neither the server nor the apps contain advertising or \
analytics that follow you.</p>\
<h2>What leaves the server</h2><ul>\
<li>Sign-in, invitation and notification emails pass through the mail provider the server \
uses{second}.</li>\
<li>A report of content is mailed to whoever runs the server, through the same mail provider.\
</li>\
<li>A phone notification, with its title and text, passes through Apple or Google. An Android app \
built with notifications includes Firebase Messaging, which registers the installation with \
Google.</li>\
<li>A workspace's administrators may connect it to other services (such as GitHub or a web \
address of theirs), which then receive what the connection sends. A member\u{2019}s key or connected \
app can also have events sent to an address.</li>{mail_sent}{slack_sent}{news}{previews}{sent}{paying}\
{front}{copies}{server_reports}{web_reports}</ul>\
<h2>Crash reports from the official apps</h2><p>The official iPhone and Android apps send crash \
reports to Tracklet's makers through Sentry, unless you turn off \u{201c}Send crash reports\u{201d} \
in the app's settings. A report says what failed in the app and on which kind of phone and system; \
email addresses, links, keys and quoted text are removed first, and it is not linked to your \
account. This server is not involved.</p>\
<p>The official Mac app does the same, unless you turn off \u{201c}Send crash reports\u{201d} in \
Preferences, under Privacy. A report says where in the app's code it stopped and on which macOS; \
the same text is removed first, and so are your computer's name and the name of your home folder. \
After a hard crash the report also carries a copy of the crashed part of the app's memory, from \
which Sentry reads where the code stopped; that copy itself is not kept. Copies of the Mac app \
built by anyone else send nothing.</p>\
<h2>On your device</h2><p>The apps keep a copy of what you have opened so that they work without a \
network. Signing out removes it. The phone apps use the camera or your photos only when you choose \
to attach one.</p>\
<h2>How long it is kept</h2><p>Content stays until it is deleted in the workspace or the workspace \
is. Something deleted can be restored for at least about 30 days. The log that apps catch up from is \
shortened after about {retention} days. {backups}</p>\
<h2>Your choices</h2><p>You may ask to see, correct, export or delete what concerns you: write to \
{contact}. <a href=\"account-deletion\">Deleting your account</a> says what that removes. The \
connection between the apps and the server is encrypted (HTTPS).{vault} Apart from what this \
page calls encrypted, Tracklet does not itself encrypt what the server stores.</p>\
<p class=\"small\">Last changed {UPDATED}.</p>"
    )
}

fn support(operator: &Operator) -> String {
    let Operator { name, host, .. } = operator;
    let contact = contact(operator);
    format!(
        "<p>For help with Tracklet on {host}, write to {contact}. {name} runs this server and \
answers.</p>\
<h2>Signing in</h2><p>Enter your email address and the code mailed to it, or open the link in that \
mail on the same device. A code lasts 15 minutes. If nothing arrives, look in the junk folder; \
a server may be open to invited people only.</p>\
<h2>Using another server</h2><p>The phone apps name their server on the sign-in screen: tap it to \
enter the address of yours.</p>\
<h2>Notifications</h2><p>Turn them on from the inbox or the settings, and choose there what you \
are told. They also need to be allowed in the phone's own settings.</p>\
<h2>Your data</h2><p><a href=\"privacy\">Privacy policy</a> · \
<a href=\"account-deletion\">Deleting your account</a></p>"
    )
}

fn terms(operator: &Operator) -> String {
    let Operator { name, host, .. } = operator;
    let contact = contact(operator);
    format!(
        "<p>These terms cover the use of the Tracklet server at {host}. {name} runs it: \
{contact}. By signing in you agree to them.</p>\
<h2>What is not allowed</h2><p>Do not write, upload or share anything that is illegal, that \
harasses, threatens or abuses people, that is hateful or sexually explicit, that is spam, or that \
you have no right to share. There is no tolerance for such content or for people who abuse \
others.</p>\
<h2>Report and block</h2><p>In the apps you can report an issue or a comment, and block the \
person who wrote it so that you no longer see what they write. Reports go to {contact}, who aims \
to act within 24 hours: content that breaks these terms is removed and the account of whoever \
posted it may be closed.</p>\
<h2>Your content</h2><p>What you write stays yours. You allow the server to keep it and show it \
to the people of the workspace you put it in.</p>\
<p><a href=\"privacy\">Privacy policy</a></p>\
<p class=\"small\">Last changed {UPDATED}.</p>"
    )
}

fn deletion(cfg: &Config, operator: &Operator) -> String {
    let Operator { host, .. } = operator;
    let contact = contact(operator);
    let deleted = crate::erase::DELETED_NAME;
    let backups = backups(cfg);
    let plan = if matches!(cfg.billing, crate::billing::BillingConfig::Stripe(_)) {
        PLAN_CANCELLED
    } else {
        ""
    };
    format!(
        "<p>To delete your Tracklet account on {host}, open Settings in the phone app or in the \
browser, choose \"Delete account\" and type the code mailed to your address. You can also write to \
{contact} from the address you sign in with and ask for it to be deleted.</p>\
<h2>What is deleted</h2><ul><li>The account, your name and email address.</li>\
<li>Every signed-in device, key, connected app and registered phone.</li>\
<li>Sign-in mails and invitations to your address.</li>\
<li>Your memberships, notifications, favorites, drafts, reminders, settings and private views.</li>\
<li>Links to your chat accounts.</li>\
<li>The list of people you blocked, and the reports you sent. Reports about what you wrote are \
kept for up to 12 months.</li>\
{plan}</ul>\
<h2>What stays</h2><p>Issues, comments, documents and files you added where others read them stay \
in the workspace, shown as written by \"{deleted}\". So does the record of changes made there, \
including those an agent made. The log of actions by agents and connected tools, with what each was \
given and returned, stays for up to a year, or longer while its conversation is in use. Ask if something among them should go too. If \
you are the only owner of a workspace that has other members, make one of them owner first. If \
you are the only member of a workspace, tick it when you delete your account: the workspace, \
everything in it and its files are deleted with your account.</p>\
<h2>Copies</h2><p>{CHANGE_LOG_KEPT} {backups}</p>\
<p class=\"small\">Last changed {UPDATED}.</p>"
    )
}

/// A page that loads nothing but its own style.
pub(crate) fn respond(status: StatusCode, title: &str, body: &str) -> impl IntoResponse + use<> {
    let page = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<title>{title} · Tracklet</title><style>{STYLE}</style></head>\
<body><main><h1>{title}</h1>{body}</main></body></html>"
    );
    let style = base64::engine::general_purpose::STANDARD.encode(Sha256::digest(STYLE.as_bytes()));
    let policy = format!(
        "default-src 'none'; style-src 'sha256-{style}'; base-uri 'none'; frame-ancestors 'none'"
    );
    (
        status,
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8".to_string()),
            (header::CONTENT_SECURITY_POLICY, policy),
            (header::REFERRER_POLICY, "no-referrer".to_string()),
            (
                HeaderName::from_static("x-content-type-options"),
                "nosniff".to_string(),
            ),
        ],
        page,
    )
}
