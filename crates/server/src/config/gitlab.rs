//! The server's GitLab application (`GITLAB_*`).
//!
//! Owns: `GitLabConfig`, its reading and the link base of an instance. Must not: call GitLab.

/// The server's GitLab application (ADR 0031), or only its instance: with `GITLAB_URL` and no
/// application, GitLab connects with read-only personal access tokens and adds no hooks.
#[derive(Clone)]
pub struct GitLabConfig {
    /// `GITLAB_URL`: the instance, `https://gitlab.com` by default.
    pub url: String,
    /// Empty when the server has no GitLab application (tokens only).
    pub client_id: String,
    pub client_secret: String,
    /// `GITLAB_UNSIGNED_HOOKS=1`: take hook deliveries without a signature (GitLab before 19).
    pub unsigned_hooks: bool,
    /// `GITLAB_TOKEN_URL`: the instance read with personal access tokens, when it is not `url`
    /// (a corporate GitLab while OAuth stays on gitlab.com). `None`: `url`.
    pub token_url: Option<String>,
}

impl GitLabConfig {
    /// The `https://` address links to the instance of the connection `external_id`
    /// (`host:user`) point to: the token instance's, or `url`'s.
    pub fn link_base(&self, external_id: &str) -> String {
        let https = |u: &str| {
            let host = u
                .strip_prefix("https://")
                .or_else(|| u.strip_prefix("http://"))
                .unwrap_or(u);
            format!("https://{}", host.trim_end_matches('/'))
        };
        let host = external_id.rsplit_once(':').map_or("", |(h, _)| h);
        match &self.token_url {
            Some(t) if https(t) == format!("https://{host}") => https(t),
            _ => https(&self.url),
        }
    }

    /// Every instance this server reads: `url`, and `token_url` when it is another.
    pub fn instances(&self) -> Vec<&str> {
        let mut all = vec![self.url.as_str()];
        all.extend(self.token_url.as_deref().filter(|t| *t != self.url));
        all
    }
}

impl std::fmt::Debug for GitLabConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GitLabConfig")
            .field("url", &self.url)
            .field("client_id", &self.client_id)
            .finish_non_exhaustive()
    }
}

pub(super) fn gitlab(var: &impl Fn(&str) -> Option<String>) -> Option<GitLabConfig> {
    if var("GITLAB_CLIENT_ID").is_none()
        && var("GITLAB_CLIENT_SECRET").is_none()
        && var("GITLAB_URL").is_none()
        && var("GITLAB_TOKEN_URL").is_none()
    {
        return None;
    }
    Some(GitLabConfig {
        url: var("GITLAB_URL")
            .unwrap_or_else(|| "https://gitlab.com".into())
            .trim_end_matches('/')
            .to_string(),
        client_id: var("GITLAB_CLIENT_ID").unwrap_or_default(),
        client_secret: var("GITLAB_CLIENT_SECRET").unwrap_or_default(),
        unsigned_hooks: var("GITLAB_UNSIGNED_HOOKS").is_some_and(|v| v.trim() == "1"),
        token_url: var("GITLAB_TOKEN_URL").map(|u| u.trim_end_matches('/').to_string()),
    })
}
