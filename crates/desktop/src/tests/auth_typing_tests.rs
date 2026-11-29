//! Sign-in and onboarding inputs: the shortcut-heavy string typed into every field lands verbatim
//! (no step change, nothing submitted), derived fields follow, Tab moves on and Esc goes back.
//!
//! Depends on: `typing_tests::TYPED`.
use super::typing_tests::TYPED;
use crate::screens::auth::{AuthEvent, AuthView, Field as AuthField, Step};
use gpui::{Entity, TestAppContext, VisualTestContext};
use ui::TextInput;

type Field = fn(&AuthView) -> Entity<TextInput>;

struct Host {
    name: &'static str,
    step: Step,
    field: Field,
    /// The input is hidden until "Connect to a self-hosted server" is chosen.
    server: bool,
    /// Step Esc leads to (`None`: Esc stays or skips, not checked).
    back: Option<Step>,
}

fn boot_auth(cx: &mut TestAppContext, step: Step) -> (Entity<AuthView>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        crate::keymap::install(cx);
    });
    let (view, vcx) = cx.add_window_view(move |window, cx| AuthView::new(step, false, window, cx));
    vcx.run_until_parked();
    (view, vcx)
}

fn focus(view: &Entity<AuthView>, vcx: &mut VisualTestContext, field: Field) -> Entity<TextInput> {
    let input = view.read_with(vcx, |t, _| field(t));
    vcx.update(|window, cx| crate::app::focus_input(&input, window, cx));
    vcx.run_until_parked();
    input
}

fn check(h: &Host, cx: &mut TestAppContext) {
    let (view, vcx) = boot_auth(cx, h.step);
    if h.server {
        view.update(vcx, |t, cx| {
            t.show_server = true;
            cx.notify();
        });
        vcx.run_until_parked();
    }
    // Steps with one main field focus it themselves.
    let input = focus(&view, vcx, h.field);
    vcx.simulate_input(TYPED);
    vcx.run_until_parked();
    input.read_with(vcx, |i, _| assert_eq!(i.text(), TYPED, "[{}]", h.name));
    assert!(
        vcx.update(|window, cx| input.read(cx).is_focused(window)),
        "[{}] lost focus while typing",
        h.name
    );
    view.read_with(vcx, |t, _| {
        assert_eq!(t.step, h.step, "[{}] typing changed the step", h.name);
        assert!(!t.busy, "[{}] typing submitted the form", h.name);
    });
    if let Some(back) = h.back {
        vcx.simulate_keystrokes("escape");
        view.read_with(vcx, |t, _| assert_eq!(t.step, back, "[{}] Esc", h.name));
    }
}

macro_rules! auth_hosts {
    ($($id:ident => $step:ident, $field:ident, $server:expr, $back:expr;)*) => {$(
        #[gpui::test]
        fn $id(cx: &mut TestAppContext) {
            check(
                &Host {
                    name: stringify!($id),
                    step: Step::$step,
                    field: |t| t.$field.clone(),
                    server: $server,
                    back: $back,
                },
                cx,
            );
        }
    )*};
}

auth_hosts! {
    server_url => Landing, server, true, None;
    sign_in_email => Email, email, false, Some(Step::Landing);
    sign_in_code => Code, code, false, Some(Step::Landing);
    join_code => Join, join_code, false, Some(Step::Join);
    workspace_name => Workspace, ws_name, false, Some(Step::Welcome);
    workspace_slug => Workspace, ws_slug, false, Some(Step::Welcome);
    team_name => Team, team_name, false, Some(Step::Workspace);
    team_key => Team, team_key, false, Some(Step::Workspace);
    invite_emails => Invite, invites, false, Some(Step::Command);
}

#[gpui::test]
fn each_form_step_focuses_its_first_field(cx: &mut TestAppContext) {
    let fields: [(Step, Field); 5] = [
        (Step::Email, |t| t.email.clone()),
        (Step::Code, |t| t.code.clone()),
        (Step::Workspace, |t| t.ws_name.clone()),
        (Step::Team, |t| t.team_name.clone()),
        (Step::Invite, |t| t.invites.clone()),
    ];
    let (view, vcx) = boot_auth(cx, Step::Landing);
    for (step, field) in fields {
        view.update_in(vcx, |t, w, cx| t.goto(step, w, cx));
        vcx.run_until_parked();
        let input = view.read_with(vcx, |t, _| field(t));
        assert!(
            vcx.update(|window, cx| input.read(cx).is_focused(window)),
            "{step:?}"
        );
    }
}

#[gpui::test]
fn derived_fields_follow_and_tab_moves_to_the_next_one(cx: &mut TestAppContext) {
    let (view, vcx) = boot_auth(cx, Step::Workspace);
    vcx.simulate_input("Acme Inc [c]");
    vcx.run_until_parked();
    view.read_with(vcx, |t, cx| {
        assert_eq!(t.ws_name.read(cx).text(), "Acme Inc [c]");
        assert_eq!(t.ws_slug.read(cx).text(), "acme-inc-c");
    });
    vcx.simulate_keystrokes("tab");
    vcx.run_until_parked();
    let slug = view.read_with(vcx, |t, _| t.ws_slug.clone());
    assert!(
        vcx.update(|window, cx| slug.read(cx).is_focused(window)),
        "Tab moves from the name to the URL"
    );
    vcx.simulate_input("x");
    slug.read_with(vcx, |i, _| assert_eq!(i.text(), "acme-inc-cx"));
}

type Events = std::rc::Rc<std::cell::RefCell<Vec<String>>>;

fn watch(view: &Entity<AuthView>, vcx: &mut VisualTestContext) -> Events {
    let events: Events = Default::default();
    let sink = events.clone();
    vcx.update(|_, cx| {
        cx.subscribe(view, move |_, ev: &AuthEvent, _| {
            sink.borrow_mut().push(format!("{ev:?}"))
        })
        .detach();
    });
    events
}

#[gpui::test]
fn an_account_without_workspace_joins_one_or_creates_one(cx: &mut TestAppContext) {
    let (view, vcx) = boot_auth(cx, Step::Landing);
    let events = watch(&view, vcx);
    view.update_in(vcx, |t, w, cx| t.start_join(w, cx));
    vcx.run_until_parked();
    vcx.simulate_input("nonsense");
    vcx.simulate_keystrokes("enter");
    assert!(events.borrow().is_empty(), "nothing to accept");
    view.read_with(vcx, |t, _| assert!(t.error.is_some() && !t.busy));
    vcx.simulate_keystrokes("cmd-a");
    vcx.simulate_input("tracklet://invite/inv_abc123");
    vcx.simulate_keystrokes("enter");
    assert_eq!(*events.borrow(), ["AcceptInvite { code: \"inv_abc123\" }"]);
    // The server refused: the error shows under the field and the form is usable again.
    view.update(vcx, |t, cx| {
        t.fail("Invalid or expired invitation.".into(), cx)
    });
    view.read_with(vcx, |t, _| {
        assert!(!t.busy);
        assert!(matches!(t.error, Some((f, _)) if f == AuthField::JoinCode));
    });
    // Creating instead goes through the onboarding and Back leads here again.
    view.update_in(vcx, |t, w, cx| t.goto(Step::Welcome, w, cx));
    vcx.run_until_parked();
    vcx.simulate_keystrokes("escape");
    view.read_with(vcx, |t, _| assert_eq!(t.step, Step::Join));
}

#[gpui::test]
fn create_workspace_from_the_app_can_be_cancelled(cx: &mut TestAppContext) {
    let (view, vcx) = boot_auth(cx, Step::Landing);
    let events = watch(&view, vcx);
    view.update_in(vcx, |t, w, cx| t.start_new_workspace(w, cx));
    vcx.run_until_parked();
    view.read_with(vcx, |t, _| assert_eq!(t.step, Step::Workspace));
    vcx.simulate_keystrokes("escape");
    assert_eq!(*events.borrow(), ["Cancel"]);
}

#[gpui::test]
fn an_invite_link_waits_for_sign_in_then_fills_the_join_form(cx: &mut TestAppContext) {
    let (view, vcx) = boot_auth(cx, Step::Landing);
    let events = watch(&view, vcx);
    let link = "tracklet://invite/inv_fromlink";
    // Signed out: asked to sign in, the link stays waiting.
    view.update(vcx, |t, cx| {
        assert!(!t.offer_invite(link, cx));
        assert!(t.banner.is_some());
    });
    // Signed in without a workspace: the form is filled, nothing is accepted yet.
    view.update_in(vcx, |t, w, cx| {
        t.start_join(w, cx);
        assert!(t.offer_invite(link, cx));
    });
    vcx.run_until_parked();
    assert!(events.borrow().is_empty());
    vcx.simulate_keystrokes("enter");
    assert_eq!(
        *events.borrow(),
        ["AcceptInvite { code: \"inv_fromlink\" }"]
    );
    // A code already in the form is not replaced; leftover junk is.
    view.update(vcx, |t, cx| {
        assert!(!t.offer_invite("tracklet://invite/inv_second", cx));
        t.join_code.update(cx, |i, cx| i.set_text("half a li", cx));
        assert!(t.offer_invite("tracklet://invite/inv_second", cx));
    });
    // Not while creating a workspace instead.
    view.update_in(vcx, |t, w, cx| {
        t.goto(Step::Welcome, w, cx);
        assert!(!t.offer_invite(link, cx));
    });
}
