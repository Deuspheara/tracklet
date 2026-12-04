//! Crash reports end to end (`services::crash_reports`): the real binary crashes on purpose
//! (`--crash-test`) and a stand-in for Sentry's ingest endpoint reads what leaves. A debug build
//! takes its DSN from `TRACKLET_SENTRY_DSN` at run time; a release build only from its own build.
//! Each run gets a home folder of its own, so the user's preferences and files are never read.
//!
//! macOS only: the Mac app is the one that reports, and the crash reporter is a second process.
#![cfg(target_os = "macos")]
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Answers every request with 200 and keeps the bodies.
fn fake_ingest() -> (u16, Arc<Mutex<Vec<Vec<u8>>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("an address").port();
    let bodies = Arc::new(Mutex::new(Vec::new()));
    let kept = bodies.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let kept = kept.clone();
            std::thread::spawn(move || {
                let mut reader = BufReader::new(stream.try_clone().expect("a stream"));
                let mut stream = stream;
                loop {
                    let mut length = 0usize;
                    let mut line = String::new();
                    loop {
                        line.clear();
                        if reader.read_line(&mut line).unwrap_or(0) == 0 {
                            return;
                        }
                        let lower = line.to_ascii_lowercase();
                        if let Some(v) = lower.strip_prefix("content-length:") {
                            length = v.trim().parse().unwrap_or(0);
                        }
                        if line == "\r\n" {
                            break;
                        }
                    }
                    let mut body = vec![0; length];
                    if reader.read_exact(&mut body).is_err() {
                        return;
                    }
                    kept.lock().unwrap().push(body);
                    let _ = stream.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\n{}");
                }
            });
        }
    });
    (port, bodies)
}

struct Run {
    home: PathBuf,
    port: u16,
    bodies: Arc<Mutex<Vec<Vec<u8>>>>,
}

impl Run {
    fn new(name: &str) -> Self {
        let home =
            std::env::temp_dir().join(format!("tracklet-crash-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let (port, bodies) = fake_ingest();
        Run { home, port, bodies }
    }

    fn prefs(&self, json: &str) {
        let dir = self
            .home
            .join("Library/Application Support/tracklet/default");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("prefs.json"), json).unwrap();
    }

    fn crash(&self, kind: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_tracklet"))
            .args(["--crash-test", kind])
            .env("HOME", &self.home)
            // The reporter's socket goes in the temporary folder, and a socket's path must stay
            // under 104 bytes: a test runner's own temporary folder can be longer.
            .env("TMPDIR", "/tmp")
            .env_remove("TRACKLET_PROFILE")
            .env(
                "TRACKLET_SENTRY_DSN",
                format!("http://public@127.0.0.1:{}/1", self.port),
            )
            .output()
            .expect("run tracklet")
    }

    /// The bodies received once `done` holds for them, or after `wait`.
    fn received(&self, wait: Duration, done: impl Fn(&[String]) -> bool) -> Vec<String> {
        let until = Instant::now() + wait;
        loop {
            let got: Vec<String> = self
                .bodies
                .lock()
                .unwrap()
                .iter()
                .map(|b| String::from_utf8_lossy(b).into_owned())
                .collect();
            if done(&got) || Instant::now() > until {
                return got;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.home);
    }
}

/// The event of an envelope: its JSON line holding `event_id` and `release`.
fn event(body: &str) -> serde_json::Value {
    body.lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .find(|v| v.get("release").is_some())
        .unwrap_or_else(|| panic!("no event in {body}"))
}

fn never_personal(event: &serde_json::Value, home: &Path) {
    let text = event.to_string();
    for absent in ["server_name", "\"user\"", "breadcrumbs", "\"request\""] {
        assert!(!text.contains(absent), "{absent} in {text}");
    }
    assert!(
        !text.contains(home.to_str().unwrap()),
        "the home folder in {text}"
    );
    let device = &event["contexts"]["device"];
    assert!(
        device.get("name").is_none(),
        "the computer's name in {device}"
    );
}

#[test]
fn a_panic_is_reported_with_the_release_and_nothing_personal() {
    let run = Run::new("panic");
    let out = run.crash("panic");
    assert_eq!(out.status.code(), Some(101), "a panic: {out:?}");
    let got = run.received(Duration::from_secs(5), |b| !b.is_empty());
    assert_eq!(got.len(), 1, "one report: {got:?}");
    let event = event(&got[0]);
    let version = env!("CARGO_PKG_VERSION");
    assert_eq!(event["release"], format!("tracklet-desktop@{version}"));
    assert_eq!(event["environment"], "development");
    assert!(
        event
            .to_string()
            .contains("Tracklet crash test: a panic, on purpose"),
        "{event}"
    );
    never_personal(&event, &run.home);
}

#[test]
fn a_native_crash_is_sent_as_a_minidump_by_the_reporter() {
    let run = Run::new("native");
    let out = run.crash("native");
    assert!(!out.status.success(), "the app aborted: {out:?}");
    let got = run.received(Duration::from_secs(20), |b| {
        b.iter().any(|b| b.contains("event.minidump"))
    });
    let body = got
        .iter()
        .find(|b| b.contains("event.minidump"))
        .unwrap_or_else(|| panic!("no minidump among {} bodies", got.len()));
    let event = event(body);
    assert_eq!(event["level"], "fatal");
    assert_eq!(
        event["release"],
        format!("tracklet-desktop@{}", env!("CARGO_PKG_VERSION"))
    );
    assert!(
        event.get("extra").is_none(),
        "the reporter's marker is removed: {event}"
    );
    never_personal(&event, &run.home);
    // Counted for the day, beside the minidumps.
    let count = std::fs::read_to_string(
        run.home
            .join("Library/Caches/tracklet/crashes/reports-today"),
    )
    .expect("the day's count");
    assert!(count.trim().ends_with(" 1"), "{count}");
}

/// Both processes read the switch: the app for its panic, the reporter for the minidump.
#[test]
fn nothing_is_sent_when_the_switch_is_off() {
    let run = Run::new("off");
    run.prefs(r#"{"crash_reports": false}"#);
    for kind in ["panic", "native"] {
        let out = run.crash(kind);
        assert!(!out.status.success(), "it crashed: {out:?}");
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(said.contains("is not sent"), "{said}");
    }
    let got = run.received(Duration::from_secs(8), |_| false);
    assert!(got.is_empty(), "sent: {got:?}");
}

#[test]
fn a_build_without_dsn_refuses_the_crash_test() {
    let out = Command::new(env!("CARGO_BIN_EXE_tracklet"))
        .args(["--crash-test", "panic"])
        .env_remove("TRACKLET_SENTRY_DSN")
        .env("HOME", std::env::temp_dir())
        .output()
        .expect("run tracklet");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("no DSN"));
}
