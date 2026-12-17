//! Email sign-in screens on `TestAppContext`: the code field, resend, the confirmation of an
//! emailed link (never used without a deliberate press) and the server address.
use crate::screens::auth::{AuthEvent, AuthView, Field, Step};
use gpui::{Entity, KeyUpEvent, Keystroke, TestAppContext, VisualTestContext};
use std::time::Duration;

type Events = std::rc::Rc<std::cell::RefCell<Vec<AuthEvent>>>;

fn boot(cx: &mut TestAppContext) -> (Entity<AuthView>, Events, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        crate::keymap::install(cx);
    });
    let (view, vcx) =
        cx.add_window_view(move |window, cx| AuthView::new(Step::Landing, false, window, cx));
    vcx.run_until_parked();
    let events: Events = Default::default();
    let sink = events.clone();
    vcx.update(|_, cx| {
        cx.subscribe(&view, move |_, ev: &AuthEvent, _| {
            sink.borrow_mut().push(ev.clone())
        })
        .detach();
    });
    (view, events, vcx)
}

fn taken(events: &Events) -> Vec<String> {
    events
        .borrow_mut()
        .drain(..)
        .map(|e| format!("{e:?}"))
        .collect()
}

fn step(view: &Entity<AuthView>, vcx: &mut VisualTestContext) -> Step {
    view.read_with(vcx, |t, _| t.step)
}

/// Landing, email typed and sent: the code screen.
fn to_code(view: &Entity<AuthView>, events: &Events, vcx: &mut VisualTestContext) {
    view.update_in(vcx, |t, w, cx| t.goto(Step::Email, w, cx));
    vcx.run_until_parked();
    vcx.simulate_input("ada@example.com");
    vcx.simulate_keystrokes("enter");
    assert_eq!(taken(events), ["SendLink { email: \"ada@example.com\" }"]);
    view.update_in(vcx, |t, w, cx| t.link_sent("ada@example.com".into(), w, cx));
    vcx.run_until_parked();
    assert_eq!(step(view, vcx), Step::Code);
}

/// Enter down and up: focused buttons act on the release.
fn press_enter(vcx: &mut VisualTestContext) {
    vcx.simulate_keystrokes("enter");
    vcx.simulate_event(KeyUpEvent {
        keystroke: Keystroke::parse("enter").unwrap(),
    });
    vcx.run_until_parked();
}

#[gpui::test]
fn the_code_screen_checks_the_shape_and_reports_a_refusal(cx: &mut TestAppContext) {
    let (view, events, vcx) = boot(cx);
    to_code(&view, &events, vcx);
    vcx.simulate_input("abcd");
    vcx.simulate_keystrokes("enter");
    assert!(taken(&events).is_empty());
    view.read_with(vcx, |t, _| {
        assert!(matches!(t.error, Some((Field::Code, _))))
    });
    vcx.simulate_keystrokes("cmd-a");
    vcx.simulate_input("ky7n 252h");
    vcx.simulate_keystrokes("enter");
    assert_eq!(
        taken(&events),
        ["Verify { email: \"ada@example.com\", code: \"KY7N252H\" }"]
    );
    view.update(vcx, |t, cx| t.fail("Invalid or expired code.".into(), cx));
    view.read_with(vcx, |t, _| {
        assert!(!t.busy && t.expired);
        let (field, message) = t.error.clone().unwrap();
        assert_eq!(field, Field::Code);
        assert!(message.contains("resend"), "{message}");
    });
    // The whole link pasted into the field works too.
    vcx.simulate_keystrokes("cmd-a");
    vcx.simulate_input("https://t.example.com/auth/open#ml_abc");
    vcx.simulate_keystrokes("enter");
    assert_eq!(taken(&events), ["UseLink { token: \"ml_abc\" }"]);
}

#[gpui::test]
fn another_mail_can_be_asked_for_after_the_countdown(cx: &mut TestAppContext) {
    let (view, events, vcx) = boot(cx);
    to_code(&view, &events, vcx);
    assert!(view.read_with(vcx, |t, _| t.resend_remaining().unwrap() > 0));
    vcx.simulate_input("ABCD");
    view.update(vcx, |t, cx| {
        // The countdown reads the real clock.
        t.resend_at = Some(web_time::Instant::now() - Duration::from_secs(1));
        t.resend(cx);
    });
    assert_eq!(taken(&events), ["SendLink { email: \"ada@example.com\" }"]);
    view.update_in(vcx, |t, w, cx| t.link_sent("ada@example.com".into(), w, cx));
    view.read_with(vcx, |t, cx| {
        assert!(t.banner.as_deref().is_some_and(|b| b.contains("new code")));
        assert_eq!(t.code.read(cx).text(), "", "the old code is cleared");
        assert!(t.resend_remaining().unwrap() > 0);
    });
    view.update(vcx, |t, cx| {
        t.fail("Too many attempts, try again in 9 minutes.".into(), cx)
    });
    view.read_with(vcx, |t, _| {
        assert!(t.error.is_none());
        assert!(t.banner.as_deref().unwrap().contains("9 minutes"));
    });
}

#[gpui::test]
fn a_sign_in_link_is_shown_and_only_a_press_uses_it(cx: &mut TestAppContext) {
    let (view, events, vcx) = boot(cx);
    view.update_in(vcx, |t, w, cx| t.offer_sign_in("ml_abc".into(), w, cx));
    vcx.run_until_parked();
    assert_eq!(step(&view, vcx), Step::Link);
    assert_eq!(taken(&events), ["PeekLink { token: \"ml_abc\" }"]);
    // An answer about another link changes nothing.
    view.update(vcx, |t, cx| {
        t.link_preview("ml_old", Ok("mallory@example.com".into()), cx);
        assert!(t.busy && t.link.as_ref().unwrap().email.is_none());
        t.link_preview("ml_abc", Ok("ada@example.com".into()), cx);
        assert!(!t.busy);
    });
    vcx.run_until_parked();
    // A stray Enter does not sign in.
    press_enter(vcx);
    assert!(taken(&events).is_empty());
    // Tab reaches the button, Enter presses it.
    vcx.simulate_keystrokes("tab");
    vcx.run_until_parked();
    press_enter(vcx);
    assert_eq!(taken(&events), ["UseLink { token: \"ml_abc\" }"]);
}

#[gpui::test]
fn a_sign_in_link_can_be_cancelled_and_a_dead_one_says_so(cx: &mut TestAppContext) {
    let (view, events, vcx) = boot(cx);
    view.update_in(vcx, |t, w, cx| t.offer_sign_in("ml_abc".into(), w, cx));
    vcx.run_until_parked();
    view.update(vcx, |t, cx| {
        t.link_preview("ml_abc", Err("Invalid or expired code.".into()), cx)
    });
    view.read_with(vcx, |t, _| {
        assert!(matches!(t.error, Some((Field::Link, _))) && !t.busy)
    });
    taken(&events);
    vcx.simulate_keystrokes("escape");
    view.read_with(vcx, |t, _| {
        assert_eq!(t.step, Step::Email);
        assert!(t.link.is_none() && !t.busy);
    });
    // Signed in already (onboarding): the link is dropped with a word about it.
    view.update_in(vcx, |t, w, cx| {
        t.start_join(w, cx);
        t.offer_sign_in("ml_abc".into(), w, cx);
        assert_eq!(t.step, Step::Join);
        assert!(t.banner.as_deref().unwrap().contains("already signed in"));
    });
    assert!(taken(&events).is_empty());
}

#[gpui::test]
fn the_server_address_is_checked_and_can_be_reset(cx: &mut TestAppContext) {
    let (view, events, vcx) = boot(cx);
    view.update_in(vcx, |t, w, cx| {
        t.show_server = true;
        t.set_server_text("http://tracklet.example.com", cx);
        t.submit(w, cx);
        assert_eq!(t.step, Step::Landing);
        assert!(matches!(&t.error, Some((Field::Server, m)) if m.contains("https")));
        t.set_server_text(" tracklet.example.com/ ", cx);
        t.submit(w, cx);
        assert_eq!(t.step, Step::Email);
    });
    assert_eq!(
        taken(&events),
        ["SetServer(\"https://tracklet.example.com\")"]
    );
    // Told by `root`: another machine is named and offers no development sign-in.
    view.update(vcx, |t, cx| {
        t.set_server("https://tracklet.example.com", cx);
        assert_eq!(t.server_label.as_deref(), Some("tracklet.example.com"));
        assert!(!t.dev_login);
        t.set_server("http://localhost:8080", cx);
        assert!(t.server_label.is_none() && t.dev_login);
    });
}

#[gpui::test]
fn enter_on_a_focused_link_only_follows_it(cx: &mut TestAppContext) {
    let (view, events, vcx) = boot(cx);
    to_code(&view, &events, vcx);
    // Focus leaves the field for the buttons below it.
    view.update_in(vcx, |t, window, cx| {
        window.focus(&t.focus, cx);
    });
    vcx.run_until_parked();
    // "Continue with login code", then "Back to login".
    vcx.simulate_keystrokes("tab tab");
    vcx.run_until_parked();
    press_enter(vcx);
    assert_eq!(step(&view, vcx), Step::Landing);
    assert!(taken(&events).is_empty(), "the form was not submitted");
    view.read_with(vcx, |t, _| assert!(t.error.is_none() && !t.busy));
}

#[gpui::test]
fn logging_out_empties_the_forms(cx: &mut TestAppContext) {
    let (view, events, vcx) = boot(cx);
    to_code(&view, &events, vcx);
    vcx.simulate_input("KY7N");
    view.update_in(vcx, |t, w, cx| {
        t.signed_out("You are logged out.".into(), w, cx)
    });
    view.read_with(vcx, |t, cx| {
        assert_eq!(t.step, Step::Landing);
        assert_eq!(t.email.read(cx).text(), "");
        assert_eq!(t.code.read(cx).text(), "");
        assert!(t.sent_to.is_empty() && t.resend_at.is_none());
        assert_eq!(t.banner.as_deref(), Some("You are logged out."));
    });
}

#[gpui::test]
fn a_second_link_is_ignored_while_the_first_is_traded(cx: &mut TestAppContext) {
    let (view, events, vcx) = boot(cx);
    view.update_in(vcx, |t, w, cx| {
        t.start_browser_sign_in(w, cx);
        t.offer_grant("first".into(), w, cx);
        t.offer_grant("second".into(), w, cx);
    });
    let sent = taken(&events);
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(sent[0].starts_with("ExchangeGrant { code: \"first\""));
    view.read_with(vcx, |t, _| assert!(t.busy && t.banner.is_none()));
}
