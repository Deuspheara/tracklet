//! Sign-in limits and the secret key's size (`AUTH_*`, `SECRET_KEY`).
//!
//! Owns: `AuthLimits`, `MIN_SECRET_KEY`. Must not: count requests (see `auth`).
use super::vars::parse_num;

/// Requests allowed per window on the endpoints that need no session.
#[derive(Clone, Copy, Debug)]
pub struct AuthLimits {
    pub window_secs: u32,
    /// Sign-in mails per email address.
    pub mail_per_email: u32,
    /// Sign-in mails requested from one client address.
    pub mail_per_ip: u32,
    /// Code attempts for one email address.
    pub verify_per_email: u32,
    /// Attempts with a six digit code for one email address in a day.
    pub digit_guesses_per_day: u32,
    /// Code and link attempts from one client address.
    pub verify_per_ip: u32,
}

impl Default for AuthLimits {
    fn default() -> Self {
        AuthLimits {
            window_secs: 15 * 60,
            mail_per_email: 5,
            mail_per_ip: 20,
            verify_per_email: 15,
            digit_guesses_per_day: 20,
            verify_per_ip: 40,
        }
    }
}

/// Shortest `SECRET_KEY` accepted.
pub const MIN_SECRET_KEY: usize = 32;

impl AuthLimits {
    pub(super) fn read(var: &impl Fn(&str) -> Option<String>) -> AuthLimits {
        let limits = AuthLimits::default();
        AuthLimits {
            window_secs: parse_num(var("AUTH_WINDOW_SECS"), limits.window_secs).max(1),
            mail_per_email: parse_num(var("AUTH_MAIL_PER_EMAIL"), limits.mail_per_email),
            mail_per_ip: parse_num(var("AUTH_MAIL_PER_IP"), limits.mail_per_ip),
            verify_per_email: parse_num(var("AUTH_VERIFY_PER_EMAIL"), limits.verify_per_email),
            digit_guesses_per_day: parse_num(
                var("AUTH_DIGIT_GUESSES_PER_DAY"),
                limits.digit_guesses_per_day,
            ),
            verify_per_ip: parse_num(var("AUTH_VERIFY_PER_IP"), limits.verify_per_ip),
        }
    }
}
