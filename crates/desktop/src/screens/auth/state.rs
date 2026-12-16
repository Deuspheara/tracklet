//! Auth/onboarding step machine, events and form state.
//!
//! Owns: `Step`, `AuthEvent`, `Field`, `LinkOffer`, `AuthView` struct, input validators.
//! Entry points: `AuthView` (built by `root`), `valid_email`.
//! Depends on: `ui::TextInput`.
use gpui::{Context, Entity, EventEmitter, FocusHandle, Subscription, prelude::*};
use ui::TextInput;
use web_time::Instant;

/// `COL_W` constant.
pub(crate) const COL_W: f32 = 288.;
/// Width of the onboarding form column (workspace, team, invite).
pub(crate) const FORM_W: f32 = 360.;
/// Sign-in / form screens: top of the logo as a fraction of the window height.
pub(crate) const TOP_FRAC: f32 = 0.254;
/// `MARK` constant.
pub(crate) const MARK: f32 = 42.;
/// Length of an emailed sign-in code, without its dash.
const CODE_LEN: usize = 8;
/// Length of the code of digits the server mails to a browser.
const DIGITS: usize = 6;
/// What the code field shows before anything is typed. The browser build asks as a browser, so
/// its mails carry digits.
pub(crate) fn code_hint() -> crate::i18n::Msg {
    if cfg!(target_family = "wasm") {
        crate::i18n::AUTH_CODE_HINT_DIGITS
    } else {
        crate::i18n::AUTH_CODE_HINT_LETTERS
    }
}
/// What is said of a code that cannot be read.
pub(crate) fn code_shape() -> crate::i18n::Msg {
    if cfg!(target_family = "wasm") {
        crate::i18n::AUTH_CODE_SHAPE_DIGITS
    } else {
        crate::i18n::AUTH_CODE_SHAPE_LETTERS
    }
}
/// `RESEND_SECS` constant.
pub(crate) const RESEND_SECS: u64 = 30;

/// `Step` variants.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Landing,
    Email,
    Code,
    /// Waiting for the browser to sign the person in (passkey).
    Browser,
    /// An emailed sign-in link was opened: confirm before using it.
    Link,
    /// Signed in without any workspace: accept an invitation or create one.
    Join,
    Welcome,
    Workspace,
    Team,
    Invite,
    Command,
    Shortcuts,
    Ready,
}

impl Step {
    /// Position among the seven tutorial dots (`None` for the sign-in screens).
    pub(crate) fn dot(self) -> Option<usize> {
        match self {
            Step::Welcome => Some(0),
            Step::Workspace => Some(1),
            Step::Team => Some(2),
            Step::Invite => Some(3),
            Step::Command => Some(4),
            Step::Shortcuts => Some(5),
            Step::Ready => Some(6),
            _ => None,
        }
    }
    /// Dark full-bleed onboarding pages use `bg.window`; sign-in uses `bg.canvas`.
    pub(crate) fn is_tutorial(self) -> bool {
        matches!(
            self,
            Step::Welcome | Step::Command | Step::Shortcuts | Step::Ready
        )
    }
}

/// `AuthEvent` variants.
#[derive(Clone, Debug)]
pub enum AuthEvent {
    SendLink {
        email: String,
    },
    /// Spend the typed code of the mail sent to `email`.
    Verify {
        email: String,
        code: String,
    },
    /// Ask whose sign-in link `token` is (nothing is used up).
    PeekLink {
        token: String,
    },
    /// Sign in with the confirmed (or pasted) link token.
    UseLink {
        token: String,
    },
    /// Open the browser page that signs in with a passkey (again, when already waiting).
    BrowserSignIn,
    /// Trade the code the browser sent back, with the secret it was asked for.
    ExchangeGrant {
        code: String,
        verifier: String,
    },
    DevLogin {
        email: String,
    },
    CreateWorkspace {
        name: String,
        slug: String,
        team_name: String,
        team_key: String,
    },
    Invite {
        emails: Vec<String>,
    },
    SetServer(String),
    /// Accept the invitation `code` with the signed-in account.
    AcceptInvite {
        code: String,
    },
    /// Leave "Create workspace" opened from the app.
    Cancel,
    SignOut,
    Finish,
}
impl EventEmitter<AuthEvent> for AuthView {}

/// Where an inline error is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    Email,
    Code,
    WsName,
    WsSlug,
    TeamName,
    TeamKey,
    Invites,
    Server,
    JoinCode,
    Link,
}

/// A sign-in link waiting for the user's answer.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LinkOffer {
    pub(crate) token: String,
    /// Whose link it is, once the server said so.
    pub(crate) email: Option<String>,
}

/// `AuthView` state.
pub struct AuthView {
    pub step: Step,
    pub(crate) email: Entity<TextInput>,
    pub(crate) code: Entity<TextInput>,
    pub(crate) ws_name: Entity<TextInput>,
    pub(crate) ws_slug: Entity<TextInput>,
    pub(crate) team_name: Entity<TextInput>,
    pub(crate) team_key: Entity<TextInput>,
    pub(crate) invites: Entity<TextInput>,
    pub(crate) server: Entity<TextInput>,
    pub(crate) join_code: Entity<TextInput>,
    /// "Create workspace" was opened from the running app: the first step can be cancelled.
    pub(crate) from_app: bool,
    /// The account has no workspace: onboarding leads back to the Join step.
    pub(crate) no_workspace: bool,
    pub(crate) busy: bool,
    pub(crate) error: Option<(Field, String)>,
    /// Rate-limit / connectivity banner shown above the form.
    pub(crate) banner: Option<String>,
    pub(crate) sent_to: String,
    pub(crate) link: Option<LinkOffer>,
    /// The server signs apps in through the browser (passkeys).
    pub(crate) browser_sign_in: bool,
    /// The secret of the browser sign-in under way.
    pub(crate) verifier: Option<String>,
    /// Host of the server being signed in to, when it is not this machine.
    pub(crate) server_label: Option<String>,
    pub(crate) resend_at: Option<Instant>,
    pub(crate) slug_touched: bool,
    pub(crate) key_touched: bool,
    pub(crate) show_server: bool,
    pub(crate) dev_login: bool,
    pub(crate) focus: FocusHandle,
    /// The server rejected the code as expired: offer `Resend code`.
    pub(crate) expired: bool,
    pub(crate) _subs: Vec<Subscription>,
}

/// Input.
pub(crate) fn input(
    cx: &mut Context<AuthView>,
    placeholder: &'static str,
    multiline: bool,
) -> Entity<TextInput> {
    cx.new(|cx| TextInput::new(cx, placeholder, multiline))
}

/// Valid email.
pub fn valid_email(e: &str) -> bool {
    let e = e.trim();
    let Some((local, domain)) = e.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !e.contains(char::is_whitespace)
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains('@')
}

/// The words of pasted text that may hold a link or a secret.
fn pasted_words(pasted: &str) -> impl Iterator<Item = &str> {
    pasted
        .split(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'' | '(' | ')' | '#'))
        .map(|w| w.trim_end_matches(['.', ',', ':', ';']))
}

/// The sign-in token in whatever was pasted: the token, the app link or the emailed web link.
pub(crate) fn sign_in_token_from(pasted: &str) -> Option<String> {
    pasted_words(pasted).find_map(|word| {
        let tail = word.rsplit_once("/auth/").map_or(word, |(_, t)| t);
        let token = tail.split(['?', '/']).next()?;
        crate::services::deep_link::is_sign_in_token(token).then(|| token.to_string())
    })
}

/// The typed sign-in code without spacing: 8 letters and digits (never 0, O, 1 or I), as the
/// server mails the desktop app, or 6 digits, as it mails a browser.
pub(crate) fn code_from(typed: &str) -> Option<String> {
    let code: String = typed
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let characters = code.len() == CODE_LEN
        && code
            .chars()
            .all(|c| c.is_ascii_alphanumeric() && !matches!(c, '0' | 'O' | '1' | 'I'));
    let digits = code.len() == DIGITS && code.chars().all(|c| c.is_ascii_digit());
    (characters || digits).then_some(code)
}

/// The invitation code in whatever was pasted: the code, a `tracklet://invite/` link (or any
/// link ending in `/invite/<code>`), or the whole invitation email.
pub(crate) fn invite_code_from(pasted: &str) -> Option<String> {
    pasted_words(pasted).find_map(|word| {
        let tail = word.rsplit_once("/invite/").map_or(word, |(_, t)| t);
        let code = tail.split(['?', '/']).next()?;
        crate::services::deep_link::is_invite_code(code).then(|| code.to_string())
    })
}

/// Slugify.
pub(crate) fn slugify(s: &str) -> String {
    let mut out = String::new();
    for c in s.trim().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').chars().take(40).collect()
}

/// Team key from.
pub(crate) fn team_key_from(name: &str) -> String {
    let letters: String = name.chars().filter(|c| c.is_ascii_alphabetic()).collect();
    letters.to_ascii_uppercase().chars().take(3).collect()
}

/// Parse emails.
pub(crate) fn parse_emails(s: &str) -> Vec<String> {
    s.split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{code_from, invite_code_from, sign_in_token_from};

    #[test]
    fn codes_are_read_however_they_are_typed() {
        let code = Some("KY7N252H".to_string());
        assert_eq!(code_from(" ky7n-252h "), code);
        assert_eq!(code_from("KY7N 252H"), code);
        for bad in [
            "",
            "KY7N",
            "KY7N-252O",
            "KY7N-2521",
            "ml_abcdef",
            "KY7N-252H9",
            "48192",
            "4819270",
        ] {
            assert_eq!(code_from(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_six_digits_mailed_to_a_browser_are_a_code() {
        assert_eq!(code_from(" 481 027 "), Some("481027".to_string()));
    }

    #[test]
    fn finds_the_sign_in_token_in_what_was_pasted() {
        let token = Some("ml_Ab-9_x".to_string());
        for pasted in [
            "ml_Ab-9_x",
            "tracklet://auth/ml_Ab-9_x",
            "https://t.example.com/auth/open#ml_Ab-9_x",
            "Or open: <https://t.example.com/auth/open#ml_Ab-9_x>.",
        ] {
            assert_eq!(sign_in_token_from(pasted), token, "{pasted}");
        }
        for other in ["KY7N-252H", "ml_", "tracklet://invite/inv_a", "html_page"] {
            assert_eq!(sign_in_token_from(other), None, "{other}");
        }
    }

    #[test]
    fn finds_the_invitation_code_in_what_was_pasted() {
        let code = Some("inv_Ab-9_x".to_string());
        assert_eq!(invite_code_from(" inv_Ab-9_x "), code);
        assert_eq!(invite_code_from("tracklet://invite/inv_Ab-9_x/"), code);
        assert_eq!(
            invite_code_from("https://x.test/invite/inv_Ab-9_x?utm=1"),
            code
        );
        assert_eq!(invite_code_from("https://x.test/invite#inv_Ab-9_x"), code);
        let mail = "Accept your invitation with this code:\n\ninv_Ab-9_x\n\nOr open: ...";
        assert_eq!(invite_code_from(mail), code);
        assert_eq!(
            invite_code_from("Or open: <tracklet://invite/inv_Ab-9_x>."),
            code
        );
        assert_eq!(invite_code_from("tracklet://issue/ENG-1"), None);
        assert_eq!(invite_code_from("inv_"), None);
        assert_eq!(invite_code_from("hello"), None);
    }
}
