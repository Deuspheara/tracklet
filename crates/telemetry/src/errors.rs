//! Error reports to Sentry (feature `sentry`; ADR 0033). Off unless `SENTRY_DSN` is set, so a
//! server run by anyone else sends nothing.
//!
//! Sent: `error!` events and panics, nothing else (no breadcrumbs, spans, sessions, logs or
//! request data). Every event goes through `before_send`, which first applies the throttle (10
//! events of one kind and 60 in all per hour, per process) and then `scrub`, the rules of
//! docs/sentry.md ("What leaves a device"): it keeps the message, the exception and the stack,
//! removes request, user, extra, breadcrumbs, the server name and all but a few contexts, and masks
//! what could be personal or secret in texts and tag values (`mask`). One table of cases,
//! `tests/scrub_cases.json`, holds this filter and the browser app's to the same rules.
//! The release, environment and commit come from `release` (shared with the apps' builds).
//!
//! Owns: `Settings`, `Source`, `init`, `layer`, `send_test`, `scrub`, `mask`, `Throttle`, `kind`,
//! `note_panic_places` (the last three also used by the Mac app's reporter).
use crate::release::Release;
use regex::{Captures, Regex};
use sentry::protocol::{Context, Event, Value};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};
use tracing_subscriber::{Layer, filter::LevelFilter, registry::LookupSpan};

/// Events of one kind per window.
pub const PER_KIND: u32 = 10;
/// Events of all kinds per window.
pub const PER_PROCESS: u32 = 60;
/// The throttle's window.
pub const WINDOW: Duration = Duration::from_secs(3600);
/// Kinds remembered at once; a new kind past this is dropped until a window ends.
const MAX_KINDS: usize = 256;
/// The contexts kept (docs/sentry.md): the machine and the program, never the event's fields.
/// The Rust SDK names its runtime context `rust`.
const KEPT_CONTEXTS: [&str; 5] = ["os", "runtime", "rust", "device", "app"];
/// Where the tracing layer puts the event's file and line: read by `kind`, then removed.
const LOCATION: &str = "Rust Tracing Location";
/// Where the tracing layer puts the event's fields: only `error` is kept, masked, at the end of
/// the message.
const FIELDS: &str = "Rust Tracing Fields";

/// The settings, read from the environment like the rest of the server's.
#[derive(Clone)]
pub struct Settings {
    /// `SENTRY_DSN`.
    pub dsn: String,
    /// The release, environment and commit (`TRACKLET_BUILD`, `SENTRY_ENVIRONMENT` and
    /// `TRACKLET_COMMIT`, the first and last baked into the image).
    pub release: Release,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            dsn: String::new(),
            release: Release::server(|_| None),
        }
    }
}

/// The DSN stays out of logs.
impl std::fmt::Debug for Settings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Settings")
            .field("release", &self.release)
            .finish_non_exhaustive()
    }
}

impl Settings {
    /// `None` without `SENTRY_DSN`: reports are off. Empty values count as unset.
    pub fn read(get: impl Fn(&str) -> Option<String>) -> Option<Settings> {
        let var = |k: &str| {
            get(k)
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        Some(Settings {
            dsn: var("SENTRY_DSN")?,
            release: Release::server(var),
        })
    }

    /// Refuse a DSN Sentry would not accept, rather than reporting nothing without a word.
    pub fn check(&self) -> Result<(), String> {
        self.dsn
            .parse::<sentry::types::Dsn>()
            .map(|_| ())
            .map_err(|_| "SENTRY_DSN is not a Sentry DSN".to_string())
    }
}

/// Who is reporting.
#[derive(Clone, Copy, Debug)]
pub struct Source {
    /// The process, sent as the `component` tag (the server name, the host's, is never sent).
    pub component: &'static str,
    /// The crates whose frames are ours, for grouping and for the throttle's kind of a panic.
    pub in_app: &'static [&'static str],
}

/// Start reporting. Call before the async runtime starts (Sentry's order) and keep the guard
/// until the process ends: dropping it sends what waits, for at most two seconds. `None` when
/// the DSN cannot be read (`Settings::check` refuses it first).
pub fn init(settings: &Settings, source: Source) -> Option<sentry::ClientInitGuard> {
    let dsn = settings.dsn.parse().ok()?;
    let throttle = Arc::new(Mutex::new(Throttle::default()));
    let commit = settings.release.commit.clone();
    let component = source.component;
    let mut options = sentry::ClientOptions::default();
    options.dsn = Some(dsn);
    options.release = Some(settings.release.name.clone().into());
    options.environment = Some(settings.release.environment.clone().into());
    options.in_app_include = source.in_app.to_vec();
    options.send_default_pii = false;
    // The stack of the `error!` call: frames hold code only.
    options.attach_stacktrace = true;
    options.max_breadcrumbs = 0;
    options.before_breadcrumb = Some(Arc::new(|_| None));
    options.auto_session_tracking = false;
    options.before_send = Some(Arc::new(move |mut event| {
        // A panic while the lock was held must not stop every report after it.
        let allowed = throttle
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .allow(&kind(&event), Instant::now());
        if !allowed {
            return None;
        }
        event.tags.insert("component".into(), component.into());
        Some(scrub(event, commit.as_deref()))
    }));
    let guard = sentry::init(options);
    note_panic_places();
    guard.is_enabled().then_some(guard)
}

/// Wrap the panic hook (Sentry's, once `sentry::init` has set it) to note where each panic
/// happened, for [`kind`]: stack frames cannot tell, inlined ones lose their crate's name. Call
/// once, after `sentry::init`.
pub fn note_panic_places() {
    let next = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(at) = info.location() {
            let at = format!("{}:{}", at.file(), at.line());
            PANIC_AT.with(|p| *p.borrow_mut() = Some(at));
        }
        next(info);
    }));
}

/// The tracing layer: `error!` events only, as Sentry events; spans and other levels never
/// reach it, so it costs nothing on the hot paths.
pub fn layer<S>() -> impl Layer<S>
where
    S: tracing::Subscriber + for<'a> LookupSpan<'a>,
{
    sentry::integrations::tracing::ErrorLayer::new().with_filter(LevelFilter::ERROR)
}

/// Send one test event and wait for it to leave (`server --send-test-error`). The id to look
/// for in Sentry, or why nothing was sent.
pub fn send_test() -> Result<String, String> {
    let client = sentry::Hub::current()
        .client()
        .ok_or("error reports are off: set SENTRY_DSN")?;
    let id = sentry::capture_message(
        "Tracklet test error report: this server's reports reach Sentry",
        sentry::Level::Error,
    );
    if id.is_nil() {
        return Err("the event was not sent (throttled)".into());
    }
    if !client.flush(Some(Duration::from_secs(10))) {
        return Err("the event did not leave within 10 seconds".into());
    }
    Ok(id.simple().to_string())
}

thread_local! {
    /// Where the panic being reported happened: set by our hook around Sentry's, read by
    /// `before_send`, which runs on the same thread.
    static PANIC_AT: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// What the throttle counts an event as: the `error!` call's place, a panic's place, or else
/// the kind of event.
pub fn kind(event: &Event) -> String {
    if let Some(Context::Other(location)) = event.contexts.get(LOCATION) {
        let file = location.get("file").and_then(Value::as_str).unwrap_or("?");
        let line = location.get("line").and_then(Value::as_u64).unwrap_or(0);
        return format!("{file}:{line}");
    }
    let panic = event
        .exception
        .values
        .iter()
        .any(|e| e.mechanism.as_ref().is_some_and(|m| m.ty == "panic"));
    if panic && let Some(at) = PANIC_AT.with(|p| p.borrow_mut().take()) {
        return format!("panic at {at}");
    }
    match event.exception.values.last() {
        Some(exception) => format!("exception:{}", exception.ty),
        None => "message".into(),
    }
}

/// At most `PER_KIND` events of one kind and `PER_PROCESS` in all per `WINDOW`, counted in
/// fixed windows from each kind's first event.
#[derive(Debug, Default)]
pub struct Throttle {
    kinds: HashMap<String, (Instant, u32)>,
    all: Option<(Instant, u32)>,
}

impl Throttle {
    /// Whether an event of `kind` may be sent at `now`; counts it when it may.
    pub fn allow(&mut self, kind: &str, now: Instant) -> bool {
        let fresh = |start: Instant| now.saturating_duration_since(start) >= WINDOW;
        if self.all.is_none_or(|(start, _)| fresh(start)) {
            self.all = Some((now, 0));
        }
        if !self.kinds.contains_key(kind) && self.kinds.len() >= MAX_KINDS {
            self.kinds.retain(|_, (start, _)| !fresh(*start));
            if self.kinds.len() >= MAX_KINDS {
                return false;
            }
        }
        let entry = self.kinds.entry(kind.to_string()).or_insert((now, 0));
        if fresh(entry.0) {
            *entry = (now, 0);
        }
        let all = self.all.as_mut().expect("set above");
        if entry.1 >= PER_KIND || all.1 >= PER_PROCESS {
            return false;
        }
        entry.1 += 1;
        all.1 += 1;
        true
    }
}

/// Keep what helps fix the error, remove or mask the rest (docs/sentry.md). `commit` is added as
/// a tag; the values of the other tags are masked.
pub fn scrub(mut event: Event<'static>, commit: Option<&str>) -> Event<'static> {
    event.request = None;
    event.user = None;
    event.extra.clear();
    event.modules.clear();
    event.breadcrumbs.values.clear();
    event.server_name = None;
    event.transaction = None;
    event.culprit = None;
    for value in event.tags.values_mut() {
        *value = mask(value);
    }
    if let Some(commit) = commit {
        event.tags.insert("commit".into(), commit.into());
    }
    // The `error` field of an `error!` call says what failed: it joins the message.
    let error = match event.contexts.get(FIELDS) {
        Some(Context::Other(fields)) => fields
            .get("error")
            .and_then(Value::as_str)
            .map(String::from),
        _ => None,
    };
    if let Some(error) = error {
        event.message = Some(match event.message.take() {
            Some(message) => format!("{message}: {error}"),
            None => error,
        });
    }
    event.message = event.message.as_deref().map(mask);
    if let Some(entry) = &mut event.logentry {
        entry.message = mask(&entry.message);
        entry.params.retain(|v| !v.is_object() && !v.is_array());
        for param in &mut entry.params {
            if let Value::String(s) = param {
                *s = mask(s);
            }
        }
    }
    event
        .contexts
        .retain(|name, _| KEPT_CONTEXTS.contains(&name.as_str()));
    match event.contexts.get_mut("device") {
        Some(Context::Device(device)) => device.name = None,
        Some(Context::Other(device)) => {
            device.remove("name");
        }
        _ => {}
    }
    for exception in &mut event.exception.values {
        exception.value = exception.value.as_deref().map(mask);
        if let Some(stack) = &mut exception.stacktrace {
            clean_frames(stack);
        }
    }
    if let Some(stack) = &mut event.stacktrace {
        clean_frames(stack);
    }
    for thread in &mut event.threads.values {
        if let Some(stack) = &mut thread.stacktrace {
            clean_frames(stack);
        }
    }
    event
}

/// Frames keep where they are, never values (Rust has none today; another SDK part might).
fn clean_frames(stack: &mut sentry::protocol::Stacktrace) {
    stack.registers.clear();
    for frame in &mut stack.frames {
        frame.vars.clear();
        frame.pre_context.clear();
        frame.context_line = None;
        frame.post_context.clear();
    }
}

static URL_USERINFO: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)\b([a-z][a-z0-9+.\-]*://)[^\s/@:]+:[^\s/@]*@"));
static URL_QUERY: LazyLock<Regex> =
    LazyLock::new(|| re(r#"(?i)\b([a-z][a-z0-9+.\-]*://[^\s?#"'<>]*)[?#][^\s"'<>]*"#));
static BEARER: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)\b(bearer|basic)\s+\S+"));
static SECRET_VALUE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r#"(?i)\b([a-z_\-]*(?:token|secret|password|passwd|pwd|apikey|api_key|key|signature|sig|code|auth|authorization|credential|session|cookie)s?)=[^\s&,;"'<>)]+"#,
    )
});
static KNOWN_TOKEN: LazyLock<Regex> = LazyLock::new(|| {
    re(concat!(
        // Tracklet's own: `tl…_`, agents, personal keys, invitations, sign-in mails, Slack and
        // GitHub connections.
        r"\b(?:(?:tl[a-z]*|agt|pat|inv|ml|slk|ghc)_[A-Za-z0-9_\-]{16,}",
        r"|gh[pousr]_[A-Za-z0-9]{16,}|github_pat_[A-Za-z0-9_]{16,}|glpat-[A-Za-z0-9_\-]{16,}",
        r"|xox[abeprs]-[A-Za-z0-9\-]{8,}|sntry[su]_[A-Za-z0-9+/=_\-]{16,}|sk-ant-[A-Za-z0-9_\-]{16,}",
        r"|eyJ[A-Za-z0-9_\-]+\.[A-Za-z0-9_\-]+\.[A-Za-z0-9_\-]+)",
    ))
});
static EMAIL: LazyLock<Regex> =
    LazyLock::new(|| re(r"[A-Za-z0-9._%+\-]+@[A-Za-z0-9\-]+(?:\.[A-Za-z0-9\-]+)*\.[A-Za-z]{2,}"));
static IPV4: LazyLock<Regex> = LazyLock::new(|| re(r"\b(?:\d{1,3}\.){3}\d{1,3}\b"));
static IPV6: LazyLock<Regex> =
    LazyLock::new(|| re(r"\b(?:[0-9A-Fa-f]{1,4}:){3,7}[0-9A-Fa-f]{1,4}\b"));
static PG_DETAIL: LazyLock<Regex> = LazyLock::new(|| re(r"\(([^()\n]*)\)=\([^()\n]*\)"));
static DOUBLE_QUOTED: LazyLock<Regex> = LazyLock::new(|| re(r#""[^"\n]+""#));
static CURLY_DOUBLE: LazyLock<Regex> = LazyLock::new(|| re("\u{201c}[^\u{201d}\n]+\u{201d}"));
static GUILLEMETS: LazyLock<Regex> = LazyLock::new(|| re("\u{ab}[^\u{bb}\n]+\u{bb}"));
// The closing ’ is also the apostrophe: one followed by a letter (don’t) is inside the text.
static CURLY_SINGLE: LazyLock<Regex> =
    LazyLock::new(|| re("\u{2018}(?:[^\u{2019}\n]|\u{2019}[\\p{L}\\p{N}])+\u{2019}"));
static LONG_RUN: LazyLock<Regex> = LazyLock::new(|| re(r"[A-Za-z0-9+/=_\-]{32,}"));
static UUID: LazyLock<Regex> = LazyLock::new(|| {
    re(r"[0-9A-Fa-f]{8}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{12}")
});

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a valid pattern")
}

/// Mask what could be personal or secret in a text (docs/sentry.md, "Masked"), in this order: a
/// URL's credentials, query and fragment, `Bearer`/`Basic` credentials, `name=value` secrets,
/// known token shapes, email and IP addresses, Postgres key details, quoted text (often what a
/// person typed), then runs of 32 or more hex or base64 characters with a digit. UUIDs stay, as
/// ids; text between backticks stays, as names from the code.
pub fn mask(text: &str) -> String {
    let t = URL_USERINFO.replace_all(text, "${1}[secret]@");
    let t = URL_QUERY.replace_all(&t, "${1}?[query]");
    let t = BEARER.replace_all(&t, "${1} [token]");
    let t = SECRET_VALUE.replace_all(&t, "${1}=[token]");
    let t = KNOWN_TOKEN.replace_all(&t, "[token]");
    let t = EMAIL.replace_all(&t, "[email]");
    let t = IPV4.replace_all(&t, "[ip]");
    let t = IPV6.replace_all(&t, "[ip]");
    let t = PG_DETAIL.replace_all(&t, "(${1})=([text])");
    let t = DOUBLE_QUOTED.replace_all(&t, "\"[text]\"");
    let t = CURLY_DOUBLE.replace_all(&t, "\u{201c}[text]\u{201d}");
    let t = GUILLEMETS.replace_all(&t, "\u{ab}[text]\u{bb}");
    let t = CURLY_SINGLE.replace_all(&t, "\u{2018}[text]\u{2019}");
    let t = single_quoted(&t);
    let t = LONG_RUN.replace_all(&t, |c: &Captures| long_run(&c[0]));
    t.into_owned()
}

/// `'…'` on one line whose quotes do not touch a letter or digit outside: an apostrophe inside a
/// word (can't) is not a quote.
fn single_quoted(text: &str) -> Cow<'_, str> {
    let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let mut out = String::new();
    let mut done = 0;
    let mut from = 0;
    while let Some(open) = text[from..].find('\'').map(|i| from + i) {
        from = open + 1;
        if word(text[..open].chars().next_back()) {
            continue;
        }
        // The first quote after it that ends a word, on the same line.
        let rest = &text[open + 1..];
        let line = rest.find('\n').map_or(rest, |end| &rest[..end]);
        let close = line
            .match_indices('\'')
            .map(|(i, _)| open + 1 + i)
            .find(|&i| i > open + 1 && !word(text[i + 1..].chars().next()));
        if let Some(close) = close {
            out.push_str(&text[done..open]);
            out.push_str("'[text]'");
            done = close + 1;
            from = close + 1;
        }
    }
    if done == 0 {
        return Cow::Borrowed(text);
    }
    out.push_str(&text[done..]);
    Cow::Owned(out)
}

/// A run of hex or base64 characters: each piece between UUIDs, less the separators at its ends
/// (`/`, `-`, `_`), is a secret when it is 32 or more characters with a digit (a run without one
/// is a name from the code).
fn long_run(run: &str) -> String {
    let mut out = String::with_capacity(run.len());
    let mut at = 0;
    for uuid in UUID.find_iter(run) {
        push_piece(&mut out, &run[at..uuid.start()]);
        out.push_str(uuid.as_str());
        at = uuid.end();
    }
    push_piece(&mut out, &run[at..]);
    out
}

fn push_piece(out: &mut String, piece: &str) {
    let separator = |c: char| matches!(c, '/' | '-' | '_');
    let core = piece.trim_matches(separator);
    if core.len() >= 32 && core.bytes().any(|b| b.is_ascii_digit()) {
        let start = piece.len() - piece.trim_start_matches(separator).len();
        out.push_str(&piece[..start]);
        out.push_str("[secret]");
        out.push_str(&piece[start + core.len()..]);
    } else {
        out.push_str(piece);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sentry::protocol::{
        Breadcrumb, DeviceContext, Exception, Frame, LogEntry, Map, Mechanism, Request, Stacktrace,
        User,
    };

    fn location(file: &str, line: u64) -> Context {
        let map: Map<String, Value> =
            [("file".into(), file.into()), ("line".into(), line.into())].into();
        Context::Other(map)
    }

    #[test]
    fn scrub_removes_request_user_extra_and_masks_the_rest() {
        let mut event = Event {
            message: Some("sync of ada@example.com failed".into()),
            logentry: Some(LogEntry {
                message: "token=abc123 for ada@example.com".into(),
                params: vec!["ada@example.com".into(), 3.into(), serde_json_obj()],
            }),
            request: Some(Request {
                url: "https://x.test/?t=1".parse().ok(),
                ..Default::default()
            }),
            user: Some(User {
                email: Some("ada@example.com".into()),
                ..Default::default()
            }),
            server_name: Some("host-1".into()),
            ..Default::default()
        };
        event.extra.insert("body".into(), "secret".into());
        event.modules.insert("serde".into(), "1".into());
        event
            .tags
            .insert("route".into(), "/x?email=ada@example.com".into());
        event.breadcrumbs.values.push(Breadcrumb::default());
        event
            .contexts
            .insert(LOCATION.into(), location("crates/server/src/x.rs", 9));
        event.contexts.insert(
            FIELDS.into(),
            Context::Other(
                [
                    ("error".into(), "no user 'ada' with ada@example.com".into()),
                    ("title".into(), "My private issue".into()),
                ]
                .into(),
            ),
        );
        event
            .contexts
            .insert("app".into(), Context::Other(Map::new()));
        event.contexts.insert(
            "device".into(),
            Context::Device(Box::new(DeviceContext {
                name: Some("Ada's laptop".into()),
                arch: Some("arm64".into()),
                ..Default::default()
            })),
        );
        event.exception.values.push(Exception {
            ty: "panic".into(),
            value: Some("index out of range for \"Hello world\"".into()),
            stacktrace: Some(Stacktrace {
                frames: vec![Frame {
                    function: Some("server::x".into()),
                    vars: [("a".into(), "b".into())].into(),
                    context_line: Some("let a = b;".into()),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        });

        let event = scrub(event, Some("f8da4873c9a7"));
        assert!(event.request.is_none());
        assert!(event.user.is_none());
        assert!(event.server_name.is_none());
        assert!(event.extra.is_empty());
        assert!(event.modules.is_empty());
        assert!(event.breadcrumbs.values.is_empty());
        assert_eq!(
            event.tags,
            [
                ("commit".to_string(), "f8da4873c9a7".to_string()),
                ("route".to_string(), "/x?email=[email]".to_string()),
            ]
            .into()
        );
        assert_eq!(
            event.message.as_deref(),
            Some("sync of [email] failed: no user '[text]' with [email]")
        );
        let entry = event.logentry.unwrap();
        assert_eq!(entry.message, "token=[token] for [email]");
        assert_eq!(entry.params, vec![Value::from("[email]"), Value::from(3)]);
        let names: Vec<&str> = event.contexts.keys().map(String::as_str).collect();
        assert_eq!(names, ["app", "device"]);
        let Some(Context::Device(device)) = event.contexts.get("device") else {
            panic!("device kept")
        };
        assert!(device.name.is_none());
        assert_eq!(device.arch.as_deref(), Some("arm64"));
        let exception = &event.exception.values[0];
        assert_eq!(
            exception.value.as_deref(),
            Some("index out of range for \"[text]\"")
        );
        let frame = &exception.stacktrace.as_ref().unwrap().frames[0];
        assert!(frame.vars.is_empty() && frame.context_line.is_none());
        assert_eq!(frame.function.as_deref(), Some("server::x"));
    }

    fn serde_json_obj() -> Value {
        Value::Object([("k".to_string(), Value::from("v"))].into_iter().collect())
    }

    #[test]
    fn scrub_without_commit_adds_no_tag() {
        let mut event = Event::default();
        event.tags.insert("a".into(), "b".into());
        assert_eq!(
            scrub(event, None).tags,
            [("a".to_string(), "b".to_string())].into()
        );
    }

    #[test]
    fn the_error_field_alone_becomes_the_message() {
        let mut event = Event::default();
        event.contexts.insert(
            FIELDS.into(),
            Context::Other([("error".into(), "pool timed out".into())].into()),
        );
        assert_eq!(
            scrub(event, None).message.as_deref(),
            Some("pool timed out")
        );
    }

    #[test]
    fn mask_keeps_uuids_and_apostrophes() {
        let id = "0b6e3c1a-5d2f-4c8e-9a71-3f2d4e5b6c7d";
        assert_eq!(
            mask(&format!("issue {id} gone")),
            format!("issue {id} gone")
        );
        assert_eq!(
            mask(&format!("/w/{id}/a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8")),
            format!("/w/{id}/[secret]")
        );
        assert_eq!(mask("don't 'x' it's"), "don't '[text]' it's");
        assert_eq!(mask("'a' 'b'"), "'[text]' '[text]'");
        assert_eq!(
            mask("\u{2018}don\u{2019}t do\u{2019} isn\u{2019}t"),
            "\u{2018}[text]\u{2019} isn\u{2019}t"
        );
        assert_eq!(
            mask("ExtremelyLongTypeNameWithoutAnyDigitsInIt"),
            "ExtremelyLongTypeNameWithoutAnyDigitsInIt"
        );
    }

    #[test]
    fn kind_is_the_call_site_or_the_panic_place() {
        let mut event = Event::default();
        assert_eq!(kind(&event), "message");
        event.exception.values.push(Exception {
            ty: "panic".into(),
            mechanism: Some(Mechanism {
                ty: "panic".into(),
                ..Default::default()
            }),
            ..Default::default()
        });
        PANIC_AT.with(|p| *p.borrow_mut() = Some("crates/server/src/a.rs:7".into()));
        assert_eq!(kind(&event), "panic at crates/server/src/a.rs:7");
        assert_eq!(kind(&event), "exception:panic", "read once");
        event
            .contexts
            .insert(LOCATION.into(), location("src/a.rs", 3));
        assert_eq!(kind(&event), "src/a.rs:3");
    }

    #[test]
    fn throttle_allows_ten_of_a_kind_per_hour() {
        let mut t = Throttle::default();
        let start = Instant::now();
        for _ in 0..PER_KIND {
            assert!(t.allow("a", start));
        }
        assert!(!t.allow("a", start + Duration::from_secs(10)));
        assert!(t.allow("b", start + Duration::from_secs(10)), "kinds apart");
        assert!(!t.allow("a", start + WINDOW - Duration::from_secs(1)));
        assert!(t.allow("a", start + WINDOW), "a new window");
    }

    #[test]
    fn throttle_allows_sixty_in_all_per_hour() {
        let mut t = Throttle::default();
        let start = Instant::now();
        for i in 0..PER_PROCESS {
            assert!(t.allow(&format!("k{}", i / 5), start));
        }
        assert!(!t.allow("new", start + Duration::from_secs(1)));
        assert!(t.allow("new", start + WINDOW));
    }

    #[test]
    fn throttle_remembers_a_bounded_number_of_kinds() {
        let mut t = Throttle::default();
        let start = Instant::now();
        for i in 0..MAX_KINDS {
            t.kinds.insert(format!("k{i}"), (start, 0));
        }
        assert!(!t.allow("one more", start), "full: dropped");
        assert!(t.allow("one more", start + WINDOW), "old kinds forgotten");
        assert!(t.kinds.len() == 1);
    }

    #[test]
    fn settings_are_off_without_a_dsn() {
        assert!(Settings::read(|_| None).is_none());
        assert!(Settings::read(|_| Some(" ".into())).is_none());
        let s = Settings::read(|k| match k {
            "SENTRY_DSN" => Some("https://key@o1.ingest.de.sentry.io/2".into()),
            "TRACKLET_BUILD" => Some("1796332537".into()),
            "TRACKLET_COMMIT" => Some("local".into()),
            _ => None,
        })
        .unwrap();
        assert!(s.check().is_ok());
        let v = env!("CARGO_PKG_VERSION");
        assert_eq!(s.release.name, format!("tracklet-server@{v}+1796332537"));
        assert_eq!(s.release.environment, "production");
        assert!(s.release.commit.is_none(), "not a commit");
        assert!(
            !format!("{s:?}").contains("key@"),
            "the DSN stays out of logs"
        );
        let bad = Settings {
            dsn: "not a dsn".into(),
            ..Default::default()
        };
        assert!(bad.check().is_err());
    }
}
