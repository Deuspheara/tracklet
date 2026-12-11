//! The store reviewers' fixed sign-in (`REVIEW_*`).
//!
//! Owns: `ReviewConfig`, its reading and its check. Must not: sign anyone in (see `review`).
/// The one address that signs in with a fixed code, and the one workspace it reaches. A part
/// left out is empty here, and refused by `Config::validate`.
#[derive(Clone)]
pub struct ReviewConfig {
    /// Lowercase.
    pub email: String,
    /// Six digits.
    pub code: String,
    /// The workspace's slug.
    pub workspace: String,
}

/// The code stays out of logs.
impl std::fmt::Debug for ReviewConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReviewConfig")
            .field("workspace", &self.workspace)
            .finish_non_exhaustive()
    }
}

impl ReviewConfig {
    pub(super) fn read(var: &impl Fn(&str) -> Option<String>) -> Option<ReviewConfig> {
        let parts = ["REVIEW_EMAIL", "REVIEW_CODE", "REVIEW_WORKSPACE"].map(var);
        parts.iter().any(Option::is_some).then(|| {
            let [email, code, workspace] = parts.map(Option::unwrap_or_default);
            ReviewConfig {
                email: email.trim().to_lowercase(),
                code: code.trim().to_string(),
                workspace: workspace.trim().to_string(),
            }
        })
    }

    pub(super) fn check(&self) -> Result<(), String> {
        if self.email.is_empty() || self.code.is_empty() || self.workspace.is_empty() {
            return Err("set REVIEW_EMAIL, REVIEW_CODE and REVIEW_WORKSPACE, or none".into());
        }
        if crate::auth::normalize_email(&self.email).is_none() {
            return Err("REVIEW_EMAIL is not an address".into());
        }
        let digits: Vec<i32> = self
            .code
            .chars()
            .filter_map(|c| c.to_digit(10).map(|d| d as i32))
            .collect();
        // One digit over and over, or each one more or one less than the last.
        let steps: Vec<i32> = digits.windows(2).map(|w| w[1] - w[0]).collect();
        let obvious = steps.iter().all(|s| *s == steps[0] && s.abs() <= 1);
        if self.code.len() != 6 || digits.len() != 6 || obvious {
            return Err("REVIEW_CODE must be six digits that are not a plain run".into());
        }
        Ok(())
    }
}
