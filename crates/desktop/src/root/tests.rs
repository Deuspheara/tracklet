//! The window root against a stand-in HTTP server: request and verify a code, an emailed link
//! from the OS, a refused session, logging out, and starting while the server cannot be reached.
//! Files stay in the test sandbox (`services::paths`); the system keychain is never used.
use super::auth::{AuthEvent, Step};
use super::session::session_store;
use super::*;
use crate::services::open_requests::OpenRequest;
use crate::services::session_store::Saved;
use gpui::{TestAppContext, VisualTestContext};
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::{Arc, Mutex};

/// The tests share the sandbox's saved session, so they take turns.
fn one_session() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Requests seen: `METHOD path [bearer] body`.
type Seen = Arc<Mutex<Vec<String>>>;

fn answer(path: &str, body: &str) -> (u16, &'static str) {
    match path {
        "/auth/magic-link" => (200, r#"{"sent":true}"#),
        "/auth/peek" => (200, r#"{"email":"ada@example.com"}"#),
        "/auth/verify" if body.contains("ml_good") => (200, r#"{"session_token":"sess_new"}"#),
        "/auth/verify" => (400, r#"{"error":"invalid or expired code"}"#),
        "/api/web/auth/options" => (200, r#"{"passkeys":true,"app_sign_in":true}"#),
        "/auth/app-grant" => (200, r#"{"session_token":"sess_browser"}"#),
        // The server of the "down" tests: a proxy answering for a stopped server.
        "/down/me" => (502, "Bad gateway"),
        "/gone/me" => (401, r#"{"error":"unauthorized"}"#),
        // A new account: signed in, in no workspace yet.
        "/me" => (200, r#"{"id":"u","workspaces":[]}"#),
        _ => (200, "{}"),
    }
}

/// A server answering one request per connection.
fn stand_in() -> (String, Seen) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let seen: Seen = Default::default();
    let log = seen.clone();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let (mut request, mut bearer, mut length) = (String::new(), String::new(), 0);
            if reader.read_line(&mut request).is_err() {
                continue;
            }
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
                    break;
                }
                let lower = line.to_ascii_lowercase();
                if let Some(v) = lower.strip_prefix("content-length:") {
                    length = v.trim().parse().unwrap_or(0);
                }
                if lower.starts_with("authorization:") {
                    bearer = line.trim().rsplit(' ').next().unwrap_or("").to_string();
                }
            }
            let mut body = vec![0; length];
            let _ = reader.read_exact(&mut body);
            let body = String::from_utf8_lossy(&body).into_owned();
            let mut words = request.split(' ');
            let (method, path) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
            log.lock()
                .unwrap()
                .push(format!("{method} {path} [{bearer}] {body}"));
            let (status, json) = answer(path, &body);
            let _ = write!(
                stream,
                "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\
                 connection: close\r\n\r\n{json}",
                json.len()
            );
        }
    });
    (url, seen)
}

/// Run the window until `done` (answers come from real threads).
fn wait(
    root: &Entity<Root>,
    vcx: &mut VisualTestContext,
    what: &str,
    done: impl Fn(&Root, &gpui::App) -> bool,
) {
    for _ in 0..500 {
        vcx.run_until_parked();
        if root.read_with(vcx, |r, cx| done(r, cx)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("never happened: {what}");
}

fn at(step: Step) -> impl Fn(&Root, &gpui::App) -> bool {
    move |r, cx| {
        let a = r.auth.read(cx);
        matches!(r.stage, Stage::Login) && a.step == step && !a.busy
    }
}

#[gpui::test]
fn email_sign_in_link_and_log_out(cx: &mut TestAppContext) {
    let _one = one_session();
    cx.executor().allow_parking();
    cx.update(|cx| {
        ui::init(cx);
        crate::keymap::install(cx);
    });
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let handle = rt.handle().clone();
    let (url, seen) = stand_in();
    let (root, vcx) =
        cx.add_window_view(move |window, cx| Root::new(handle.clone(), Instant::now(), window, cx));
    let auth = root.read_with(vcx, |r, _| r.auth.clone());

    // The email screen asks for a mail; the code screen follows.
    auth.update_in(vcx, |a, w, cx| {
        a.show_server = true;
        a.set_server_text(&url, cx);
        a.submit(w, cx);
    });
    vcx.run_until_parked();
    auth.update_in(vcx, |a, w, cx| {
        a.set_email("ada@example.com", cx);
        a.submit(w, cx);
    });
    wait(&root, vcx, "the code screen", at(Step::Code));

    // A refused code stays on the screen.
    auth.update(vcx, |_, cx| {
        cx.emit(AuthEvent::Verify {
            email: "ada@example.com".into(),
            code: "AAAAAAAA".into(),
        })
    });
    wait(&root, vcx, "the refusal", |r, cx| {
        r.auth.read(cx).error.is_some()
    });

    // The emailed link, handed over by the OS: previewed, nothing used.
    root.update_in(vcx, |r, w, cx| {
        r.open_external(
            OpenRequest::Url("tracklet://auth/ml_good?server=https://evil.example".into()),
            w,
            cx,
        )
    });
    wait(&root, vcx, "the confirmation", |r, cx| {
        let a = r.auth.read(cx);
        a.step == Step::Link && a.link.as_ref().is_some_and(|l| l.email.is_some())
    });
    assert!(
        !seen
            .lock()
            .unwrap()
            .iter()
            .any(|s| s.contains("ml_good") && s.contains("verify")),
        "not used before the press"
    );
    auth.update(vcx, |a, cx| a.confirm_link(cx));
    wait(&root, vcx, "onboarding of the new account", at(Step::Join));
    root.read_with(vcx, |r, _| {
        assert_eq!(r.server, url, "a link never changes the server");
        assert_eq!(r.token.as_deref(), Some("sess_new"));
    });

    // Log out: the server is told, the saved session goes, the address stays.
    let sessions = session_store().unwrap();
    sessions
        .save(&Saved {
            server: url.clone(),
            token: "sess_new".into(),
            account_id: uuid::Uuid::from_u128(7),
            workspace_id: uuid::Uuid::from_u128(8),
        })
        .unwrap();
    let cache = crate::services::paths::cache_root().unwrap();
    let copies = [
        cache.join("attachments/signed-out"),
        cache.join("agent/signed-out/prompt.md"),
    ];
    for file in &copies {
        crate::platform::fs::create_dir_all(file.parent().unwrap()).unwrap();
        crate::platform::fs::write(file, "x").unwrap();
    }
    auth.update_in(vcx, |a, w, cx| a.sign_out(w, cx));
    wait(&root, vcx, "the first screen", |r, cx| {
        at(Step::Landing)(r, cx) && r.token.is_none()
    });
    wait(&root, vcx, "the server hearing of it", |_, _| {
        seen.lock()
            .unwrap()
            .iter()
            .any(|s| s.starts_with("POST /auth/sign-out [sess_new]"))
    });
    assert_eq!(sessions.load(), None);
    assert!(
        copies.iter().all(|f| !f.exists()),
        "cached copies are removed"
    );
    assert_eq!(sessions.last_server().as_deref(), Some(url.as_str()));
    root.read_with(vcx, |r, cx| {
        assert_eq!(
            r.auth.read(cx).banner.as_deref(),
            Some("You are logged out.")
        );
    });
}

/// A `tracklet://signin/` link can come from any web page: it is traded only by the sign-in this
/// app is waiting for, with the secret whose hash the browser page got.
#[gpui::test]
fn browser_sign_in_takes_only_the_code_it_waits_for(cx: &mut TestAppContext) {
    let _one = one_session();
    cx.executor().allow_parking();
    cx.update(|cx| {
        ui::init(cx);
        crate::keymap::install(cx);
    });
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let handle = rt.handle().clone();
    let (url, seen) = stand_in();
    let (root, vcx) =
        cx.add_window_view(move |window, cx| Root::new(handle.clone(), Instant::now(), window, cx));
    let auth = root.read_with(vcx, |r, _| r.auth.clone());
    auth.update_in(vcx, |a, w, cx| {
        a.show_server = true;
        a.set_server_text(&url, cx);
        a.submit(w, cx);
    });
    wait(&root, vcx, "the passkey button", |r, cx| {
        r.auth.read(cx).browser_sign_in
    });
    let link = "tracklet://signin/0123456789abcdef";
    let open = |root: &Entity<Root>, vcx: &mut VisualTestContext| {
        root.update_in(vcx, |r, w, cx| {
            r.open_external(OpenRequest::Url(link.into()), w, cx)
        });
        vcx.run_until_parked();
    };
    let traded = |seen: &Seen| {
        let log = seen.lock().unwrap();
        log.iter().find(|s| s.contains("app-grant")).cloned()
    };

    // Nothing is waiting for it.
    open(&root, vcx);
    assert_eq!(traded(&seen), None);

    auth.update(vcx, |_, cx| cx.emit(AuthEvent::BrowserSignIn));
    wait(&root, vcx, "the waiting screen", at(Step::Browser));
    let page = vcx.opened_url().expect("the page opens");
    let verifier = auth.read_with(vcx, |a, _| a.verifier.clone().unwrap());
    assert_eq!(page, crate::services::app_grant::page_url(&url, &verifier));
    assert!(!page.contains(&verifier), "the secret stays here");

    open(&root, vcx);
    wait(&root, vcx, "signed in", at(Step::Join));
    assert!(traded(&seen).unwrap().contains(&verifier));
    root.read_with(vcx, |r, _| {
        assert_eq!(r.token.as_deref(), Some("sess_browser"));
    });
}

/// Save a session for `server` and, when `copy`, a local database with sync cursor 7.
fn saved_session(server: &str, account: u128, copy: bool) -> Saved {
    let saved = Saved {
        server: server.into(),
        token: "sess_kept".into(),
        account_id: uuid::Uuid::from_u128(account),
        workspace_id: uuid::Uuid::from_u128(account + 1),
    };
    session_store().unwrap().save(&saved).unwrap();
    let path = session::data_path(saved.account_id, saved.workspace_id).unwrap();
    let _ = std::fs::remove_file(&path);
    if copy {
        let store = store_sqlite::SqliteStore::open(&path, saved.workspace_id).unwrap();
        store
            .apply_sync(sync_client::PersistBatch {
                cursor: Some(7),
                ..Default::default()
            })
            .unwrap();
        store.close();
    }
    saved
}

/// Start a window root and connect it with `saved`, as a launch with that session does.
fn launch<'a>(
    cx: &'a mut TestAppContext,
    rt: &tokio::runtime::Runtime,
    saved: &Saved,
) -> (Entity<Root>, &'a mut VisualTestContext) {
    cx.executor().allow_parking();
    cx.update(|cx| {
        ui::init(cx);
        crate::keymap::install(cx);
    });
    let handle = rt.handle().clone();
    let (root, vcx) =
        cx.add_window_view(move |window, cx| Root::new(handle.clone(), Instant::now(), window, cx));
    let saved = saved.clone();
    root.update_in(vcx, |r, w, cx| {
        r.server = saved.server.clone();
        r.stage = Stage::Connecting;
        r.connect(saved.token, Some(saved.workspace_id), w, cx);
    });
    (root, vcx)
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap()
}

/// An address nothing listens on.
fn dead_server() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    format!("http://{}", listener.local_addr().unwrap())
}

fn opens_from_the_local_copy(cx: &mut TestAppContext, server: String, account: u128) {
    let _one = one_session();
    let rt = runtime();
    let saved = saved_session(&server, account, true);
    let (root, vcx) = launch(cx, &rt, &saved);
    wait(&root, vcx, "the app", |r, _| {
        matches!(r.stage, Stage::Ready(_))
    });
    root.read_with(vcx, |r, _| {
        let link = &r.links[0];
        assert_eq!(link.sync.status().cursor, 7, "the local data is loaded");
        assert_eq!(link.sync.config().workspace_id, saved.workspace_id);
        link.sync.shutdown();
    });
    assert_eq!(
        session_store().unwrap().load(),
        Some(saved),
        "still signed in"
    );
}

#[gpui::test]
fn an_unreachable_server_opens_the_local_copy(cx: &mut TestAppContext) {
    opens_from_the_local_copy(cx, dead_server(), 100);
}

#[gpui::test]
fn a_server_that_is_down_opens_the_local_copy(cx: &mut TestAppContext) {
    let (url, _seen) = stand_in();
    opens_from_the_local_copy(cx, format!("{url}/down"), 200);
}

#[gpui::test]
fn without_a_local_copy_an_unreachable_server_shows_sign_in(cx: &mut TestAppContext) {
    let _one = one_session();
    let rt = runtime();
    let saved = saved_session(&dead_server(), 300, false);
    let (root, vcx) = launch(cx, &rt, &saved);
    wait(&root, vcx, "sign-in", |r, cx| {
        matches!(r.stage, Stage::Login) && r.auth.read(cx).banner.is_some()
    });
    assert_eq!(
        session_store().unwrap().load(),
        Some(saved),
        "kept for later"
    );
}

#[gpui::test]
fn an_ended_session_shows_sign_in_despite_a_local_copy(cx: &mut TestAppContext) {
    let _one = one_session();
    let rt = runtime();
    let (url, _seen) = stand_in();
    let saved = saved_session(&format!("{url}/gone"), 400, true);
    let (root, vcx) = launch(cx, &rt, &saved);
    wait(&root, vcx, "sign-in", |r, cx| {
        matches!(r.stage, Stage::Login) && r.auth.read(cx).banner.is_some()
    });
    assert_eq!(session_store().unwrap().load(), None);
}

#[gpui::test]
fn the_window_can_be_moved_before_anyone_is_signed_in(cx: &mut TestAppContext) {
    let _one = one_session();
    let rt = runtime();
    let saved = saved_session(&dead_server(), 500, false);
    let (root, vcx) = launch(cx, &rt, &saved);
    wait(&root, vcx, "sign-in", |r, _| {
        matches!(r.stage, Stage::Login)
    });
    // The sign-in screens have no controls of their own up there: the bare title bar does it.
    let at = |y: f32| gpui::point(gpui::px(300.), gpui::px(y));
    let held = gpui::MouseButton::Left;
    vcx.simulate_mouse_down(at(10.), held, Default::default());
    vcx.simulate_mouse_move(at(14.), held, Default::default());
    vcx.simulate_mouse_up(at(14.), held, Default::default());
    assert_eq!(vcx.update(|_, cx| ui::window_moves(cx)), 1);
    // Lower down is the screen.
    vcx.simulate_mouse_down(at(200.), held, Default::default());
    vcx.simulate_mouse_move(at(204.), held, Default::default());
    vcx.simulate_mouse_up(at(204.), held, Default::default());
    assert_eq!(vcx.update(|_, cx| ui::window_moves(cx)), 1);
}
