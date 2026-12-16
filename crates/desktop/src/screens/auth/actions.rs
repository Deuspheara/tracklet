//! Auth form behaviour: construction, answers from `root`, navigation, submit, keys. The email
//! sign-in itself (code, link, resend, errors) is in `sign_in`.
//!
//! Owns: `impl AuthView` mutations.
//! Entry points: `AuthView::new`, `set_server`, `submit`, `goto`, `back`.
//! Depends on: `state`.
use super::state::*;
use crate::i18n::{self, t};
use crate::services::server_url;
use gpui::{App, Context, FocusHandle, Focusable, KeyDownEvent, Window};
use ui::TextInputEvent;

impl AuthView {
    /// New.
    pub fn new(step: Step, dev_login: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let email = input(cx, t(i18n::AUTH_EMAIL_PLACEHOLDER), false);
        let code = input(cx, t(code_hint()), false);
        let ws_name = input(cx, "Acme Inc.", false);
        let ws_slug = input(cx, "acme", false);
        let team_name = input(cx, i18n::t(i18n::MAC_ONBOARDING_ENGINEERING), false);
        let team_key = input(cx, "ENG", false);
        let invites = input(cx, "email@example.com, email2@example.com...", true);
        let server = input(cx, "https://tracklet.example.com", false);
        let join_code = input(cx, "tracklet://invite/... or inv_...", false);
        let mut subs = Vec::new();
        for (inp, f) in [
            (&email, Field::Email),
            (&code, Field::Code),
            (&ws_name, Field::WsName),
            (&ws_slug, Field::WsSlug),
            (&team_name, Field::TeamName),
            (&team_key, Field::TeamKey),
            (&server, Field::Server),
            (&join_code, Field::JoinCode),
        ] {
            subs.push(cx.subscribe_in(
                inp,
                window,
                move |this: &mut Self, _i, ev: &TextInputEvent, window, cx| match ev {
                    TextInputEvent::Submit => this.submit(window, cx),
                    TextInputEvent::Cancel => this.back(window, cx),
                    TextInputEvent::Changed { .. } => {
                        this.edited(f, cx);
                    }
                    _ => {}
                },
            ));
        }
        subs.push(cx.subscribe_in(
            &invites,
            window,
            |this: &mut Self, _i, ev: &TextInputEvent, window, cx| match ev {
                // Multi-line: Cmd-Enter submits, Enter inserts a newline (handled by the input).
                TextInputEvent::Submit => this.submit(window, cx),
                TextInputEvent::Cancel => this.back(window, cx),
                TextInputEvent::Changed { .. } => this.edited(Field::Invites, cx),
                _ => {}
            },
        ));
        let v = AuthView {
            step,
            email,
            code,
            ws_name,
            ws_slug,
            team_name,
            team_key,
            invites,
            server,
            join_code,
            from_app: false,
            no_workspace: false,
            busy: false,
            error: None,
            banner: None,
            sent_to: String::new(),
            link: None,
            browser_sign_in: false,
            verifier: None,
            server_label: None,
            resend_at: None,
            slug_touched: false,
            key_touched: false,
            show_server: false,
            dev_login,
            focus: cx.focus_handle(),
            expired: false,
            _subs: subs,
        };
        v.focus_step(window, cx);
        v
    }

    /// Server text.
    pub fn server_text(&self, cx: &App) -> String {
        self.server.read(cx).text().trim().to_string()
    }
    /// The server `root` talks to: named on the sign-in screens when it is another machine, where
    /// the development sign-in is not offered.
    pub fn set_server(&mut self, server: &str, cx: &mut Context<Self>) {
        let local = server_url::is_local(server);
        self.dev_login = local;
        self.server_label = (!local).then(|| server_url::host_of(server).to_string());
        if server != server_url::DEFAULT_SERVER {
            self.server.update(cx, |i, cx| i.set_text(server, cx));
        }
        cx.notify();
    }
    /// Set server text.
    #[allow(dead_code)]
    pub fn set_server_text(&mut self, s: &str, cx: &mut Context<Self>) {
        self.server.update(cx, |i, cx| i.set_text(s, cx));
    }
    /// Set email.
    #[allow(dead_code)]
    pub fn set_email(&mut self, s: &str, cx: &mut Context<Self>) {
        self.email.update(cx, |i, cx| i.set_text(s, cx));
    }

    /// Fixtures for `--route auth-*` / `onboarding-*` captures: filled values, no network.
    // ---- answers from root ----------------------------------------------------------------
    /// Workspace created.
    pub fn workspace_created(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.busy = false;
        self.goto(Step::Invite, window, cx);
    }

    /// Invites done.
    pub fn invites_done(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.busy = false;
        self.goto(Step::Command, window, cx);
    }

    /// The signed-in account has no workspace: offer to join one or create one.
    pub fn start_join(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reset_onboarding(cx);
        self.no_workspace = true;
        self.goto(Step::Join, window, cx);
    }

    /// An invitation link arrived while the app is not open on a workspace. An account without
    /// one gets it in the Join form (true: the link is taken; it joins when the user says so).
    /// The sign-in screens say what to do and leave the link waiting (false).
    pub fn offer_invite(&mut self, link: &str, cx: &mut Context<Self>) -> bool {
        match self.step {
            Step::Join if self.no_workspace => {
                // A code already typed or pasted stays.
                if invite_code_from(self.join_code.read(cx).text()).is_some() {
                    return false;
                }
                self.join_code.update(cx, |i, cx| i.set_text(link, cx));
                self.error = None;
                cx.notify();
                true
            }
            Step::Landing | Step::Email | Step::Code | Step::Link if self.banner.is_none() => {
                self.banner = Some(t(i18n::AUTH_BANNER_INVITE).into());
                cx.notify();
                false
            }
            _ => false,
        }
    }

    /// "Create workspace" opened from the running app.
    pub fn start_new_workspace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reset_onboarding(cx);
        self.from_app = true;
        self.goto(Step::Workspace, window, cx);
    }

    /// Empty the onboarding forms and forget how the last onboarding was entered.
    pub(crate) fn reset_onboarding(&mut self, cx: &mut Context<Self>) {
        for i in [
            &self.join_code,
            &self.ws_name,
            &self.ws_slug,
            &self.team_name,
            &self.team_key,
            &self.invites,
        ] {
            i.update(cx, |i, cx| i.set_text("", cx));
        }
        self.slug_touched = false;
        self.key_touched = false;
        self.from_app = false;
        self.no_workspace = false;
    }

    /// Drop the session and return to sign-in.
    pub(crate) fn sign_out(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.reset_onboarding(cx);
        cx.emit(AuthEvent::SignOut);
        self.goto(Step::Landing, window, cx);
    }

    // ---- navigation -----------------------------------------------------------------------
    /// Goto.
    pub fn goto(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        if step != Step::Link {
            self.link = None;
        }
        if step != Step::Browser {
            self.verifier = None;
        }
        self.step = step;
        self.error = None;
        self.banner = None;
        self.busy = false;
        self.focus_step(window, cx);
        cx.notify();
    }

    /// Focus step.
    pub(crate) fn focus_step(&self, window: &mut Window, cx: &mut Context<Self>) {
        let target = match self.step {
            Step::Email => Some(&self.email),
            Step::Code => Some(&self.code),
            Step::Join => Some(&self.join_code),
            Step::Workspace => Some(&self.ws_name),
            Step::Team => Some(&self.team_name),
            Step::Invite => Some(&self.invites),
            _ => None,
        };
        match target {
            Some(i) => crate::app::focus_input(i, window, cx),
            None => window.focus(&self.focus, cx),
        }
    }

    /// `Esc` / `Back`: one step back; the invite step cannot go back (the workspace exists).
    /// "Create workspace" opened from the app is cancelled from its first step.
    pub fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if self.from_app && self.step == Step::Workspace {
            cx.emit(AuthEvent::Cancel);
            return;
        }
        let to = match self.step {
            Step::Email | Step::Code | Step::Browser => Step::Landing,
            Step::Link => Step::Email,
            Step::Welcome if self.no_workspace => Step::Join,
            Step::Workspace => Step::Welcome,
            Step::Team => Step::Workspace,
            Step::Invite => Step::Command,
            Step::Shortcuts => Step::Command,
            Step::Ready => Step::Shortcuts,
            Step::Command => Step::Invite,
            _ => return,
        };
        if self.step == Step::Invite {
            // skipping, not going back
            self.goto(Step::Command, window, cx);
            return;
        }
        if self.step == Step::Command {
            // the invite step is behind us once the workspace exists
            return;
        }
        self.goto(to, window, cx);
    }

    /// Edited.
    pub(crate) fn edited(&mut self, f: Field, cx: &mut Context<Self>) {
        // typing clears the inline error of that field (and the expired hint)
        if self.error.as_ref().is_some_and(|(ef, _)| *ef == f) {
            self.error = None;
        }
        match f {
            Field::WsName if !self.slug_touched => {
                let s = slugify(self.ws_name.read(cx).text());
                self.ws_slug.update(cx, |i, cx| i.set_text(&s, cx));
            }
            Field::WsSlug => {
                self.slug_touched = !self.ws_slug.read(cx).text().is_empty();
            }
            Field::TeamName if !self.key_touched => {
                let k = team_key_from(self.team_name.read(cx).text());
                self.team_key.update(cx, |i, cx| i.set_text(&k, cx));
            }
            Field::TeamKey => {
                self.key_touched = !self.team_key.read(cx).text().is_empty();
            }
            _ => {}
        }
        cx.notify();
    }

    /// Primary action of the current step (`Enter`, or the accent button).
    pub fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.banner = None;
        match self.step {
            Step::Landing => {
                let s = self.server_text(cx);
                if self.show_server && !s.is_empty() {
                    match server_url::normalize(&s) {
                        Ok(url) => cx.emit(AuthEvent::SetServer(url)),
                        Err(m) => {
                            self.error = Some((Field::Server, m.into()));
                            cx.notify();
                            return;
                        }
                    }
                }
                self.goto(Step::Email, window, cx)
            }
            Step::Email => {
                let e = self.email.read(cx).text().trim().to_string();
                if !valid_email(&e) {
                    self.error = Some((Field::Email, t(i18n::AUTH_EMAIL_REQUIRED).into()));
                } else {
                    self.error = None;
                    self.busy = true;
                    cx.emit(AuthEvent::SendLink { email: e });
                }
                cx.notify();
            }
            Step::Code => self.submit_code(cx),
            Step::Browser => cx.emit(AuthEvent::BrowserSignIn),
            Step::Link => self.confirm_link(cx),
            Step::Join => {
                match invite_code_from(self.join_code.read(cx).text()) {
                    Some(code) => {
                        self.error = None;
                        self.busy = true;
                        cx.emit(AuthEvent::AcceptInvite { code });
                    }
                    None => {
                        self.error = Some((
                            Field::JoinCode,
                            i18n::t(i18n::MAC_ONBOARDING_PASTE_AN_INVITATION_LINK_OR_A).into(),
                        ));
                    }
                }
                cx.notify();
            }
            Step::Welcome => self.goto(Step::Workspace, window, cx),
            Step::Workspace => {
                let n = self.ws_name.read(cx).text().trim().to_string();
                let s = self.ws_slug.read(cx).text().trim().to_string();
                if n.is_empty() {
                    self.error = Some((
                        Field::WsName,
                        i18n::t(i18n::MAC_ONBOARDING_GIVE_YOUR_WORKSPACE_ANAME).into(),
                    ));
                } else if s.len() < 2
                    || s.len() > 40
                    || !s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                {
                    self.error = Some((
                        Field::WsSlug,
                        i18n::t(i18n::MAC_ONBOARDING_USE2_TO40_LETTERS_NUMBERS).into(),
                    ));
                } else {
                    self.goto(Step::Team, window, cx);
                    return;
                }
                cx.notify();
            }
            Step::Team => {
                let n = self.team_name.read(cx).text().trim().to_string();
                let k = self.team_key.read(cx).text().trim().to_ascii_uppercase();
                if n.is_empty() {
                    self.error = Some((
                        Field::TeamName,
                        i18n::t(i18n::MAC_ONBOARDING_GIVE_YOUR_TEAM_ANAME).into(),
                    ));
                } else if !(2..=5).contains(&k.len()) || !k.chars().all(|c| c.is_ascii_alphabetic())
                {
                    self.error = Some((
                        Field::TeamKey,
                        i18n::t(i18n::MAC_ONBOARDING_USE2_TO5_LETTERS).into(),
                    ));
                } else {
                    self.error = None;
                    self.busy = true;
                    cx.emit(AuthEvent::CreateWorkspace {
                        name: self.ws_name.read(cx).text().trim().to_string(),
                        slug: self.ws_slug.read(cx).text().trim().to_string(),
                        team_name: n,
                        team_key: k,
                    });
                }
                cx.notify();
            }
            Step::Invite => {
                let emails = parse_emails(self.invites.read(cx).text());
                if emails.is_empty() {
                    // nothing typed: same as Skip
                    self.goto(Step::Command, window, cx);
                    return;
                }
                if let Some(bad) = emails.iter().find(|e| !valid_email(e)) {
                    self.error = Some((
                        Field::Invites,
                        i18n::fill(i18n::t(i18n::MAC_ONBOARDING_INVALID_EMAIL), "email", bad),
                    ));
                } else {
                    self.error = None;
                    self.busy = true;
                    cx.emit(AuthEvent::Invite { emails });
                }
                cx.notify();
            }
            Step::Command => self.goto(Step::Shortcuts, window, cx),
            Step::Shortcuts => self.goto(Step::Ready, window, cx),
            Step::Ready => {
                self.busy = true;
                cx.emit(AuthEvent::Finish);
                cx.notify();
            }
        }
    }

    /// Tab / Shift-Tab inside a two-field form: the other field of the step.
    fn focus_other_field(&self, window: &mut Window, cx: &mut Context<Self>) {
        let [a, b] = match self.step {
            Step::Workspace => [&self.ws_name, &self.ws_slug],
            Step::Team => [&self.team_name, &self.team_key],
            _ => return window.focus_next(cx),
        };
        let next = if a.read(cx).is_focused(window) { b } else { a };
        crate::app::focus_input(next, window, cx);
    }

    /// Handle key.
    pub(crate) fn on_key(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Inputs handle Enter/Esc themselves (Submit/Cancel events); this covers focus elsewhere.
        let in_input = [
            &self.email,
            &self.code,
            &self.ws_name,
            &self.ws_slug,
            &self.team_name,
            &self.team_key,
            &self.invites,
            &self.server,
            &self.join_code,
        ]
        .iter()
        .any(|i| i.read(cx).is_focused(window));
        match ev.keystroke.key.as_str() {
            // Text inputs are not tab stops: forms with two fields move between them here.
            "tab" if in_input => self.focus_other_field(window, cx),
            "tab" => {
                if ev.keystroke.modifiers.shift {
                    window.focus_prev(cx)
                } else {
                    window.focus_next(cx)
                }
            }
            // A focused button or link presses itself. A sign-in link is only used by pressing
            // its button: a stray Enter (typed while the link brought the app forward) must not
            // sign anyone in.
            "enter" if !in_input && self.step != Step::Link && self.focus.is_focused(window) => {
                self.submit(window, cx)
            }
            "escape" if !in_input => self.back(window, cx),
            _ => {}
        }
    }
}

impl Focusable for AuthView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
