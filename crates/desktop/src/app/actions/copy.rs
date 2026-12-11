//! Copy helpers for issues: identifier, URL, git branch name (configurable pattern), title.
//!
//! Owns: `slug`, `branch_name`, `Tracklet::copy_issue_field`.
//! Entry points: `copy_issue_field(id, CopyField::Branch, cx)`; `branch_name(pattern, ...)` is pure.
//! The branch pattern comes from `TRACKLET_BRANCH_PATTERN`, else `~/.config/tracklet/branch_pattern`,
//! else `{user}/{key}-{slug}`. Placeholders: `{user}` `{key}` (e.g. `eng-12`) `{team}` `{number}` `{slug}`.
//! Not allowed: rendering.
use crate::app::{CopyField, Tracklet};
use crate::i18n;
use gpui::{ClipboardItem, Context};
use model::*;
use uuid::Uuid;
use web_time::Instant;

/// Default branch pattern.
pub(crate) const DEFAULT_BRANCH_PATTERN: &str = "{user}/{key}-{slug}";

/// Lowercase ASCII slug: runs of other characters collapse to `-`, capped at 48 characters.
pub(crate) fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-')
        .chars()
        .take(48)
        .collect::<String>()
        .trim_matches('-')
        .to_string()
}

/// Fill `pattern` for one issue.
pub(crate) fn branch_name(pattern: &str, user: &str, ident: &str, title: &str) -> String {
    let (team, number) = ident.split_once('-').unwrap_or((ident, ""));
    pattern
        .replace("{user}", &slug(user))
        .replace("{key}", &ident.to_lowercase())
        .replace("{team}", &team.to_lowercase())
        .replace("{number}", number)
        .replace("{slug}", &slug(title))
}

/// The configured branch pattern.
pub(crate) fn branch_pattern() -> String {
    std::env::var("TRACKLET_BRANCH_PATTERN")
        .ok()
        .or_else(|| {
            let p = crate::services::paths::config_root()?.join("branch_pattern");
            crate::platform::fs::read_to_string(p).ok()
        })
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_BRANCH_PATTERN.to_string())
}

impl Tracklet {
    /// Copy one field of issue `id` and say so in a toast.
    pub(crate) fn copy_issue_field(&mut self, id: Uuid, what: CopyField, cx: &mut Context<Self>) {
        let (ident, title) = self.sync.read(|c| {
            c.pool
                .get(ModelKind::Issue, id)
                .map(|r| (self.lookup.identifier(r), r.str("title").to_string()))
                .unwrap_or_default()
        });
        let (label, text) = match what {
            CopyField::Id => (i18n::t(i18n::MAC_APP_ID_COPIED), ident),
            CopyField::Url => (
                i18n::t(i18n::MAC_APP_URL_COPIED),
                if crate::platform::WEB {
                    crate::platform::share_link(format!("tracklet://issue/{ident}"))
                } else {
                    format!(
                        "https://tracklet.app/{}/issue/{ident}",
                        slug(&self.lookup.workspace_name)
                    )
                },
            ),
            CopyField::Branch => {
                let user = self.lookup.user_name(self.me);
                let first = user.split(' ').next().unwrap_or("me");
                (
                    i18n::t(i18n::MAC_APP_BRANCH_COPIED),
                    branch_name(&branch_pattern(), first, &ident, &title),
                )
            }
            CopyField::Title => (i18n::t(i18n::MAC_APP_TITLE_COPIED), title),
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.toasts.push((label.to_string(), Instant::now()));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_collapses_and_trims() {
        assert_eq!(slug("Fix: the  login -- bug!"), "fix-the-login-bug");
        assert_eq!(slug("  ---  "), "");
        assert!(slug(&"a".repeat(100)).len() <= 48);
    }

    #[test]
    fn default_pattern_matches_linear_style() {
        assert_eq!(
            branch_name(DEFAULT_BRANCH_PATTERN, "Ada", "ENG-12", "Fix login bug"),
            "ada/eng-12-fix-login-bug"
        );
    }

    #[test]
    fn custom_pattern_placeholders() {
        assert_eq!(
            branch_name("feat/{team}{number}_{slug}", "x", "ENG-7", "Add Thing"),
            "feat/eng7_add-thing"
        );
    }
}
