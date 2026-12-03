//! Error reports end to end: the cases shared with the browser app (`scrub_cases.json`), and
//! what actually leaves the process, read by a stand-in for Sentry's ingest endpoint.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use telemetry::errors::{self, PER_KIND, Settings, Source};
use tracing_subscriber::layer::SubscriberExt;

#[test]
fn masking_follows_the_shared_cases() {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("scrub_cases.json")).expect("valid JSON");
    let cases = cases["cases"].as_array().expect("a list of cases");
    assert!(cases.len() >= 20);
    let mut wrong = Vec::new();
    for case in cases {
        let (name, input, output) = (&case["name"], &case["input"], &case["output"]);
        let got = errors::mask(input.as_str().expect("input"));
        if got != output.as_str().expect("output") {
            wrong.push(format!("{name}: got {got:?}, want {output}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Answers every request with 200 and keeps the bodies (envelopes are sent uncompressed).
fn fake_ingest() -> (u16, Arc<Mutex<Vec<String>>>) {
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
                    // Headers, until the blank line; the connection may carry several requests.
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
                    kept.lock()
                        .unwrap()
                        .push(String::from_utf8_lossy(&body).into_owned());
                    let _ = stream.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\n{}");
                }
            });
        }
    });
    (port, bodies)
}

#[test]
fn only_errors_and_panics_leave_and_they_are_scrubbed() {
    let (port, bodies) = fake_ingest();
    let settings = Settings {
        dsn: format!("http://public@127.0.0.1:{port}/1"),
        environment: None,
        build: Some("1796332537".into()),
        commit: Some("f8da4873c9a7".into()),
    };
    let source = Source {
        surface: "server",
        component: "worker",
        in_app: &["errors"],
    };
    let guard = errors::init(&settings, source).expect("reports on");
    let subscriber = tracing_subscriber::registry().with(errors::layer());
    let token = format!("tlr_{}", "A1b2C3d4".repeat(5) + "xyz");
    tracing::subscriber::with_default(subscriber, || {
        tracing::info!("an info line, not sent");
        tracing::warn!(email = "ada@example.com", "a warning, not sent");
        tracing::error!(
            error = "no account for ada@example.com",
            title = "My private issue",
            "sync failed with {token} for \"Quarterly plan\""
        );
        for _ in 0..PER_KIND + 2 {
            tracing::error!("the same place, throttled after ten");
        }
        // The panic handler reports on the thread that panics; a real server starts Sentry on
        // its main thread, which every other thread inherits from.
        for _ in 0..PER_KIND + 2 {
            let caught = std::panic::catch_unwind(|| {
                panic!("could not parse \"Hello from a user\" sent by bob@example.org")
            });
            assert!(caught.is_err());
        }
    });
    drop(guard); // sends what waits

    let bodies = bodies.lock().unwrap().clone();
    let all = bodies.join("\n");
    // One sync error, then ten of each repeated error and panic.
    assert_eq!(bodies.len(), 1 + 2 * PER_KIND as usize, "{all}");
    for secret in [
        "ada@example.com",
        "bob@example.org",
        "My private issue",
        "Quarterly plan",
        "Hello from a user",
        token.as_str(),
        "a warning",
        "an info line",
        "\"user\"",
        "\"request\"",
        "\"extra\"",
        "breadcrumbs",
    ] {
        assert!(!all.contains(secret), "{secret} left the process:\n{all}");
    }
    let event = |text: &str| -> serde_json::Value {
        let body = bodies.iter().find(|b| b.contains(text)).expect(text);
        // An envelope: a header line, an item header line, then the event.
        let line = body.lines().nth(2).expect("an event line");
        serde_json::from_str(line).expect("an event")
    };
    let sync = event("sync failed");
    assert_eq!(
        sync["message"],
        "sync failed with [token] for \"[redacted]\""
    );
    let fields = &sync["contexts"]["Rust Tracing Fields"];
    assert_eq!(fields["error"], "no account for [email]");
    assert!(fields.get("title").is_none(), "only the error field stays");
    assert_eq!(sync["server_name"], "worker");
    assert_eq!(sync["environment"], "production");
    assert_eq!(
        sync["release"],
        format!("tracklet-server@{}+1796332537", env!("CARGO_PKG_VERSION"))
    );
    assert_eq!(
        sync["tags"],
        serde_json::json!({ "commit": "f8da4873c9a7" })
    );
    // `error` is the default level, left out of the event.
    assert!(sync["level"].is_null() || sync["level"] == "error");
    let panic = event("could not parse");
    let exception = &panic["exception"]["values"][0];
    assert_eq!(
        exception["value"],
        "could not parse \"[redacted]\" sent by [email]"
    );
    assert!(exception["stacktrace"]["frames"].as_array().is_some());
}
