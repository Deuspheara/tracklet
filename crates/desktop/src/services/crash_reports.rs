//! Crash reports of the official Mac app to Sentry (ADR 0034, docs/sentry.md): panics, and native
//! crashes as minidumps. Only a build made with a DSN reports, and only the release workflow has
//! ours (`TRACKLET_SENTRY_DSN` at build time), so other builds send nothing and show no switch.
//!
//! A native crash cannot be reported by the process that crashed: `start` (Sentry's minidump
//! integration) starts this binary a second time, marked by an environment variable, as the crash
//! reporter. That copy never returns from `start`; it waits for the app, writes the minidump when
//! the app crashes and sends it. Everything before `start` in `main` runs in both processes.
//!
//! What leaves the Mac is what the server sends (`telemetry::errors::scrub`), with the home
//! folder written `~`, no breadcrumbs, sessions or computer name, at most 10 events of a kind per
//! hour and at most `NATIVE_PER_DAY` native crashes a day. "Send crash reports" in Preferences
//! (on unless turned off) is read again by the reporter before it sends, so turning it off holds
//! at once in both processes.
//!
//! Owns: `start`, `Reporter`, `available`, `set_enabled`, `crash_test`, `CrashTest`, `clean`,
//! `NativeCap`, `crashes_dir`. Entry points: `main` (`start`, `--crash-test`), the Preferences
//! page (`available`, `set_enabled`). Not allowed: gpui, state access.
use std::sync::atomic::{AtomicBool, Ordering};

/// Turned off by the switch in Preferences.
static ENABLED: AtomicBool = AtomicBool::new(true);
/// Whether this process reports.
static RUNNING: AtomicBool = AtomicBool::new(false);

/// Native crashes sent per day from one Mac: a crash at every launch would otherwise spend the
/// organisation's monthly quota in a day.
pub const NATIVE_PER_DAY: u32 = 5;

/// Whether this build reports crashes (an official build, reporting started).
pub fn available() -> bool {
    RUNNING.load(Ordering::Relaxed)
}

/// Follow the switch in Preferences (the reporter process reads the saved preferences itself).
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

/// What `--crash-test` does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrashTest {
    /// A Rust panic, reported by the app itself.
    Panic,
    /// An abort, reported as a minidump by the crash reporter.
    Native,
}

impl CrashTest {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "panic" => Some(Self::Panic),
            "native" => Some(Self::Native),
            _ => None,
        }
    }
}

#[cfg(not(target_family = "wasm"))]
pub use native::*;

#[cfg(not(target_family = "wasm"))]
mod native {
    use super::{CrashTest, ENABLED, NATIVE_PER_DAY, RUNNING};
    use sentry::integrations::minidump::MinidumpIntegration;
    use sentry::protocol::Event;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::Ordering;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    use telemetry::errors::{Throttle, kind, note_panic_places, scrub};
    use telemetry::release::{Surface, VERSION, release_name};
    use web_time::{Instant, SystemTime, UNIX_EPOCH};

    /// Built in by the release workflow (docs/sentry.md); absent from every other build.
    const DSN: Option<&str> = option_env!("TRACKLET_SENTRY_DSN");
    const RELEASE: Option<&str> = option_env!("TRACKLET_SENTRY_RELEASE");
    const ENVIRONMENT: Option<&str> = option_env!("TRACKLET_SENTRY_ENVIRONMENT");
    /// Our crates: their frames are the app's own, for grouping.
    const IN_APP: [&str; 7] = [
        "desktop",
        "tracklet",
        "ui",
        "sync_client",
        "store_sqlite",
        "model",
        "protocol",
    ];

    /// Keeps reporting on: hold it until `main` returns, which sends what waits (two seconds at
    /// most).
    pub struct Reporter {
        _guard: sentry::ClientInitGuard,
    }

    fn built_in(value: Option<&'static str>) -> Option<&'static str> {
        value.map(str::trim).filter(|v| !v.is_empty())
    }

    /// The DSN this build reports to. A debug build also takes one from the environment, to try
    /// reports against a stand-in for Sentry (`tests/crash_reports.rs`); a release build has only
    /// the one it was built with.
    fn dsn() -> Option<String> {
        let built = built_in(DSN).map(String::from);
        #[cfg(debug_assertions)]
        let built = built.or_else(|| {
            std::env::var("TRACKLET_SENTRY_DSN")
                .ok()
                .filter(|d| !d.trim().is_empty())
        });
        built
    }

    /// The release and environment: the workflow's names, else a local build's.
    fn release() -> (String, String) {
        let name = built_in(RELEASE)
            .map(String::from)
            .unwrap_or_else(|| release_name(Surface::Desktop, VERSION, None));
        let environment = built_in(ENVIRONMENT).unwrap_or("development").to_string();
        (name, environment)
    }

    /// Where minidumps wait to be sent, with the count of native reports of the day.
    pub fn crashes_dir() -> Option<PathBuf> {
        crate::services::paths::cache_root().map(|c| c.join("crashes"))
    }

    /// Start reporting, first thing in `main`, when the build has a DSN. `wanted` reads the
    /// switch from the saved preferences. In the crash reporter process this never returns.
    pub fn start(wanted: fn() -> bool) -> Option<Reporter> {
        let dsn = dsn()?;
        let Ok(dsn) = dsn.parse::<sentry::types::Dsn>() else {
            eprintln!("tracklet: crash reports are off: the built-in DSN is not one");
            return None;
        };
        let dir = crashes_dir()?;
        let _ = std::fs::create_dir_all(&dir);
        let minidumps = MinidumpIntegration::new()
            .crashes_dir(&dir)
            .process_name("Tracklet Crash Reporter");
        let in_reporter = minidumps.is_crash_reporter_process();
        ENABLED.store(wanted(), Ordering::Relaxed);
        let (release, environment) = release();
        let home = crate::services::paths::home();
        let throttle = Arc::new(Mutex::new(Throttle::default()));
        let mut options = sentry::ClientOptions::default();
        options.dsn = Some(dsn);
        options.release = Some(release.into());
        options.environment = Some(environment.into());
        options.in_app_include = IN_APP.to_vec();
        options.send_default_pii = false;
        options.attach_stacktrace = false;
        options.max_breadcrumbs = 0;
        options.before_breadcrumb = Some(Arc::new(|_| None));
        options.auto_session_tracking = false;
        // The computer's name.
        options.server_name = None;
        options.shutdown_timeout = Duration::from_secs(2);
        options.before_send = Some(Arc::new(move |event| {
            // The reporter started with the app: the switch may have moved since.
            let on = if in_reporter {
                wanted()
            } else {
                ENABLED.load(Ordering::Relaxed)
            };
            if !on {
                return None;
            }
            if in_reporter && !NativeCap::new(&dir).allow(today()) {
                return None;
            }
            let allowed = throttle
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .allow(&kind(&event), Instant::now());
            if !allowed {
                return None;
            }
            Some(clean(event, home.as_deref()))
        }));
        let options = options.add_integration(minidumps);
        let guard = sentry::init(options);
        // Only the app process gets here.
        note_panic_places();
        RUNNING.store(guard.is_enabled(), Ordering::Relaxed);
        Some(Reporter { _guard: guard })
    }

    /// `tracklet --crash-test panic|native`: crash on purpose, to see the report arrive in
    /// Sentry, or not when the switch is off. Refused when this build does not report.
    pub fn crash_test(test: CrashTest) -> Result<(), String> {
        if !super::available() {
            return Err("this build sends no crash reports (it has no DSN)".into());
        }
        if !ENABLED.load(Ordering::Relaxed) {
            eprintln!("tracklet: \"Send crash reports\" is off: this crash is not sent");
        }
        match test {
            CrashTest::Panic => panic!("Tracklet crash test: a panic, on purpose"),
            CrashTest::Native => std::process::abort(),
        }
    }

    /// What the server's filter does (`scrub`), then the home folder written `~` in every text
    /// of the event, paths of frames and loaded libraries included; a `/Users/<name>` of another
    /// account becomes `/Users/[user]`.
    pub fn clean(event: Event<'static>, home: Option<&Path>) -> Event<'static> {
        let event = scrub(event, None);
        let Ok(mut json) = serde_json::to_value(&event) else {
            return event;
        };
        let home = home.and_then(Path::to_str).filter(|h| h.len() > 1);
        hide_home(&mut json, home);
        serde_json::from_value(json).unwrap_or(event)
    }

    fn hide_home(value: &mut serde_json::Value, home: Option<&str>) {
        match value {
            serde_json::Value::String(s) => {
                if let Some(home) = home
                    && s.contains(home)
                {
                    *s = replace_folder(s, home, "~");
                }
                if s.contains("/Users/") {
                    *s = other_users(s);
                }
            }
            serde_json::Value::Array(items) => {
                items.iter_mut().for_each(|v| hide_home(v, home));
            }
            serde_json::Value::Object(map) => map.values_mut().for_each(|v| hide_home(v, home)),
            _ => {}
        }
    }

    /// `folder` → `with` where it is a whole folder: `/Users/ada` in `/Users/ada/x`, not in
    /// `/Users/adam`.
    fn replace_folder(s: &str, folder: &str, with: &str) -> String {
        let mut out = String::with_capacity(s.len());
        let mut rest = s;
        while let Some(at) = rest.find(folder) {
            let end = at + folder.len();
            let whole = rest[end..]
                .chars()
                .next()
                .is_none_or(|c| !(c.is_alphanumeric() || matches!(c, '.' | '_' | '-')));
            out.push_str(&rest[..at]);
            out.push_str(if whole { with } else { folder });
            rest = &rest[end..];
        }
        out.push_str(rest);
        out
    }

    /// `/Users/<name>` → `/Users/[user]` (`/Users/Shared` stays: it is nobody's).
    fn other_users(s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        let mut rest = s;
        while let Some(at) = rest.find("/Users/") {
            let after = at + "/Users/".len();
            out.push_str(&rest[..after]);
            let name_end = rest[after..]
                .find(|c: char| c == '/' || c.is_whitespace() || c == '"' || c == '\'')
                .map_or(rest.len(), |i| after + i);
            let name = &rest[after..name_end];
            out.push_str(if name.is_empty() || name == "Shared" {
                name
            } else {
                "[user]"
            });
            rest = &rest[name_end..];
        }
        out.push_str(rest);
        out
    }

    fn today() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() / 86_400)
    }

    /// The count of native reports sent today, kept in a file beside the minidumps: each crash
    /// is a new reporter process, so only a file remembers.
    pub struct NativeCap {
        file: PathBuf,
    }

    impl NativeCap {
        pub fn new(dir: &Path) -> Self {
            Self {
                file: dir.join("reports-today"),
            }
        }

        /// Whether one more may be sent on `day` (days since 1970); counts it when it may.
        pub fn allow(&self, day: u64) -> bool {
            let (seen_day, count) = std::fs::read_to_string(&self.file)
                .ok()
                .and_then(|t| {
                    let (d, c) = t.trim().split_once(' ')?;
                    Some((d.parse::<u64>().ok()?, c.parse::<u32>().ok()?))
                })
                .unwrap_or((day, 0));
            let count = if seen_day == day { count } else { 0 };
            if count >= NATIVE_PER_DAY {
                return false;
            }
            // Unwritable: send anyway, the throttle and Sentry's own limits still hold.
            let _ = std::fs::write(&self.file, format!("{day} {}", count + 1));
            true
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use serde_json::Value;

        #[test]
        fn the_home_folder_and_other_accounts_are_hidden() {
            let event: Event<'static> = serde_json::from_value(serde_json::json!({
                "message": "cannot open /Users/ada/Library/x.db",
                "exception": { "values": [{ "type": "panic", "value": "at /Users/bob/src/a.rs",
                    "stacktrace": { "frames": [{ "abs_path": "/Users/ada/tracklet/crates/x.rs" }] } }] },
                "debug_meta": { "images": [{ "type": "symbolic",
                    "name": "/Users/ada/Applications/Tracklet.app/Contents/MacOS/tracklet",
                    "image_addr": "0x1000", "image_size": 4096,
                    "id": "8f2c5a4e-8a4c-3d2e-9b1a-1c2d3e4f5a6b" }] },
                "tags": { "where": "/Users/Shared/x" }
            }))
            .unwrap();
            let out = serde_json::to_value(clean(event, Some(Path::new("/Users/ada")))).unwrap();
            assert_eq!(out["message"], "cannot open ~/Library/x.db");
            let e = &out["exception"]["values"][0];
            assert_eq!(e["value"], "at /Users/[user]/src/a.rs");
            assert_eq!(
                e["stacktrace"]["frames"][0]["abs_path"],
                "~/tracklet/crates/x.rs"
            );
            assert_eq!(
                out["debug_meta"]["images"][0]["name"],
                "~/Applications/Tracklet.app/Contents/MacOS/tracklet"
            );
            assert_eq!(out["tags"]["where"], "/Users/Shared/x");
            assert_eq!(
                replace_folder("/Users/adam/x /Users/ada", "/Users/ada", "~"),
                "/Users/adam/x ~"
            );
        }

        /// The desktop filter follows the cases shared with the server and the browser app.
        #[test]
        fn the_shared_cases_hold() {
            let cases: Value =
                serde_json::from_str(include_str!("../../../telemetry/tests/scrub_cases.json"))
                    .unwrap();
            let mut wrong = vec![];
            for case in cases["cases"].as_array().unwrap() {
                let strip = |mut v: Value| {
                    if let Some(Value::Object(e)) = v.get_mut("logentry") {
                        e.remove("formatted");
                    }
                    v
                };
                let given = strip(case["event"].clone());
                let event: Event<'static> = serde_json::from_value(given.clone()).unwrap();
                let mut got =
                    serde_json::to_value(clean(event, Some(Path::new("/Users/ada")))).unwrap();
                let map = got.as_object_mut().unwrap();
                for key in ["event_id", "timestamp", "level", "platform"] {
                    if given.get(key).is_none() {
                        map.remove(key);
                    }
                }
                if given.get("level").is_some() {
                    map.entry("level").or_insert_with(|| "error".into());
                }
                if let Some(Value::Object(contexts)) = map.get_mut("contexts") {
                    for c in contexts.values_mut() {
                        if let Value::Object(c) = c {
                            c.remove("type");
                        }
                    }
                }
                let want = strip(case["expected"].clone());
                if got != want {
                    wrong.push(format!("{}:\n  got  {got}\n  want {want}", case["name"]));
                }
            }
            assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        }

        #[test]
        fn native_reports_stop_after_five_a_day() {
            let dir = std::env::temp_dir().join(format!("tracklet-cap-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let cap = NativeCap::new(&dir);
            for _ in 0..NATIVE_PER_DAY {
                assert!(cap.allow(20_000));
            }
            assert!(!cap.allow(20_000));
            assert!(!NativeCap::new(&dir).allow(20_000), "kept in the file");
            assert!(cap.allow(20_001), "a new day");
            std::fs::write(dir.join("reports-today"), "garbage").unwrap();
            assert!(cap.allow(20_001), "an unreadable count starts again");
            let _ = std::fs::remove_dir_all(&dir);
        }

        #[test]
        fn a_build_without_dsn_reports_nothing() {
            // Tests are built without the release workflow's settings.
            assert!(built_in(DSN).is_none());
            assert!(!crate::services::crash_reports::available());
            assert_eq!(release().0, format!("tracklet-desktop@{VERSION}"));
            assert_eq!(release().1, "development");
            assert!(crash_test(CrashTest::Native).is_err());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crash_tests_are_named() {
        assert_eq!(CrashTest::parse("panic"), Some(CrashTest::Panic));
        assert_eq!(CrashTest::parse("native"), Some(CrashTest::Native));
        assert_eq!(CrashTest::parse("segv"), None);
    }
}
