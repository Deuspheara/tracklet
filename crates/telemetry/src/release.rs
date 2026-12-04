//! What a Sentry event says about the build that sent it (docs/sentry.md): the release
//! `tracklet-<surface>@<version>+<build>`, the environment and, on the server, the commit.
//! `scripts/sentry_release.sh` gives the same names to CI and the web build; a test holds them
//! together.

/// The workspace version: every crate shares it, and release tags name it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The environment when none is set: the production server reports `production` even while it
/// runs a beta version.
pub const DEFAULT_ENVIRONMENT: &str = "production";

/// One Sentry project per surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Server,
    Web,
    Desktop,
    Ios,
    Android,
}

impl Surface {
    pub const ALL: [Surface; 5] = [
        Self::Server,
        Self::Web,
        Self::Desktop,
        Self::Ios,
        Self::Android,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Server => "server",
            Self::Web => "web",
            Self::Desktop => "desktop",
            Self::Ios => "ios",
            Self::Android => "android",
        }
    }

    /// The Sentry project's slug.
    pub fn project(self) -> String {
        format!("tracklet-{}", self.as_str())
    }
}

/// `tracklet-<surface>@<version>+<build>`. The build is the commit's time in Unix seconds: it only
/// grows, so Sentry orders releases of the same version by it. Without one the name has no `+`.
pub fn release_name(surface: Surface, version: &str, build: Option<u64>) -> String {
    match build {
        Some(build) => format!("tracklet-{}@{version}+{build}", surface.as_str()),
        None => format!("tracklet-{}@{version}", surface.as_str()),
    }
}

/// The build number from a setting: digits only, else none.
pub fn build_number(raw: Option<&str>) -> Option<u64> {
    let raw = raw?.trim();
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    raw.parse().ok()
}

/// The environment from a setting (`SENTRY_ENVIRONMENT`): letters, digits, `-` and `_`, at most 64,
/// else [`DEFAULT_ENVIRONMENT`]. Sentry refuses names with `/` or line breaks.
pub fn environment(raw: Option<&str>) -> String {
    match raw.map(str::trim) {
        Some(name)
            if !name.is_empty()
                && name.len() <= 64
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') =>
        {
            name.to_string()
        }
        _ => DEFAULT_ENVIRONMENT.to_string(),
    }
}

/// The environment of an app release built from a tag's version: `beta` or `production`.
pub fn app_environment(version: &str) -> &'static str {
    if version.contains("-beta.") {
        "beta"
    } else {
        "production"
    }
}

/// The 12-character commit the deployed server was built from (`ctl.sh` names images by it), when
/// the setting is one: a copy with local changes or without git has none.
pub fn commit(raw: Option<&str>) -> Option<String> {
    let raw = raw?.trim();
    (raw.len() == 12
        && raw
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
    .then(|| raw.to_string())
}

/// What the server and the worker tell Sentry about themselves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub name: String,
    pub environment: String,
    /// The `commit` tag.
    pub commit: Option<String>,
}

impl Release {
    /// From `TRACKLET_BUILD` and `TRACKLET_COMMIT` (written into the image by `ctl.sh`) and
    /// `SENTRY_ENVIRONMENT`.
    pub fn server_from_env() -> Self {
        Self::server(|name| std::env::var(name).ok())
    }

    /// As [`Release::server_from_env`], reading settings through `var`.
    pub fn server(var: impl Fn(&str) -> Option<String>) -> Self {
        Self {
            name: release_name(
                Surface::Server,
                VERSION,
                build_number(var("TRACKLET_BUILD").as_deref()),
            ),
            environment: environment(var("SENTRY_ENVIRONMENT").as_deref()),
            commit: commit(var("TRACKLET_COMMIT").as_deref()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn release_names() {
        assert_eq!(
            release_name(Surface::Desktop, "0.2.0-beta.2", Some(1_796_400_000)),
            "tracklet-desktop@0.2.0-beta.2+1796400000"
        );
        assert_eq!(
            release_name(Surface::Server, "0.2.0", None),
            "tracklet-server@0.2.0"
        );
        let projects: Vec<_> = Surface::ALL.iter().map(|s| s.project()).collect();
        assert_eq!(
            projects,
            [
                "tracklet-server",
                "tracklet-web",
                "tracklet-desktop",
                "tracklet-ios",
                "tracklet-android"
            ]
        );
    }

    #[test]
    fn build_numbers_are_digits_only() {
        assert_eq!(build_number(Some(" 1796400000\n")), Some(1_796_400_000));
        for bad in [
            None,
            Some(""),
            Some("-1"),
            Some("12a"),
            Some("1.5"),
            Some("99999999999999999999999"),
        ] {
            assert_eq!(build_number(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn environments() {
        assert_eq!(environment(None), "production");
        assert_eq!(environment(Some("")), "production");
        assert_eq!(environment(Some("beta")), "beta");
        assert_eq!(environment(Some(" development ")), "development");
        assert_eq!(environment(Some("a/b")), "production");
        assert_eq!(environment(Some("two\nlines")), "production");
        assert_eq!(environment(Some(&"x".repeat(65))), "production");
        assert_eq!(app_environment("0.2.0-beta.3"), "beta");
        assert_eq!(app_environment("0.2.0"), "production");
    }

    #[test]
    fn commits() {
        assert_eq!(
            commit(Some("f8da4873c9a7")).as_deref(),
            Some("f8da4873c9a7")
        );
        for bad in [
            None,
            Some("f8da4873c9a7-modified"),
            Some("20261203101010"),
            Some("F8DA4873C9A7"),
        ] {
            assert_eq!(commit(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_server_reads_its_settings() {
        let settings = HashMap::from([
            ("TRACKLET_BUILD", "1796400000"),
            ("TRACKLET_COMMIT", "f8da4873c9a7"),
            ("SENTRY_ENVIRONMENT", "beta"),
        ]);
        let release = Release::server(|name| settings.get(name).map(|v| v.to_string()));
        assert_eq!(
            release.name,
            format!("tracklet-server@{VERSION}+1796400000")
        );
        assert_eq!(release.environment, "beta");
        assert_eq!(release.commit.as_deref(), Some("f8da4873c9a7"));

        let bare = Release::server(|_| None);
        assert_eq!(bare.name, format!("tracklet-server@{VERSION}"));
        assert_eq!(bare.environment, "production");
        assert_eq!(bare.commit, None);
    }

    /// The script that names releases for CI and the web build says the same as this module.
    #[test]
    #[cfg(unix)]
    fn the_script_agrees() {
        let script = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../scripts/sentry_release.sh"
        );
        let run = |args: &[&str]| {
            let out = std::process::Command::new("sh")
                .arg(script)
                .args(args)
                .env("TRACKLET_BUILD_NUMBER", "1796400000")
                .output()
                .expect("run scripts/sentry_release.sh");
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            String::from_utf8(out.stdout).unwrap().trim().to_string()
        };
        for surface in Surface::ALL {
            assert_eq!(
                run(&["name", surface.as_str()]),
                release_name(surface, VERSION, Some(1_796_400_000))
            );
        }
        assert_eq!(run(&["env"]), app_environment(VERSION));
    }
}
