//! The phone apps: the oldest versions still answered, and their link-opening identities.
//!
//! Owns: `MinApps`, `AppVersion`, `APPLE_APP_IDS` / `ANDROID_APP_CERTS` parsing. Must not: answer requests.

/// The oldest installed apps still answered; none: every version is.
#[derive(Clone, Debug, Default)]
pub struct MinApps {
    pub ios: Option<AppVersion>,
    pub android: Option<AppVersion>,
}

/// A released version such as `1.4.0`; `1.4` is the same one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AppVersion([u32; 3]);

impl AppVersion {
    pub fn parse(text: &str) -> Option<Self> {
        let mut numbers = [0; 3];
        let mut parts = text.trim().split('.');
        for (at, part) in parts.by_ref().take(3).enumerate() {
            numbers[at] = part.parse().ok()?;
        }
        parts.next().is_none().then_some(Self(numbers))
    }
}

/// The version in `value`. A server asked to refuse old apps must not start refusing none of
/// them because the number was mistyped.
pub(super) fn min_app(name: &str, value: Option<String>) -> Option<AppVersion> {
    let value = value.filter(|v| !v.trim().is_empty())?;
    let version = AppVersion::parse(&value);
    assert!(
        version.is_some(),
        "{name}={value} is not a version like 1.4.0"
    );
    version
}

/// `package=fingerprint` entries, gathered by package; entries without a `=` are left out.
pub(super) fn android_apps(entries: &[String]) -> Vec<(String, Vec<String>)> {
    let mut apps: Vec<(String, Vec<String>)> = vec![];
    for (package, fingerprint) in entries.iter().filter_map(|e| e.split_once('=')) {
        let fingerprint = fingerprint.to_ascii_uppercase();
        match apps.iter_mut().find(|(p, _)| p == package) {
            Some((_, known)) => known.push(fingerprint),
            None => apps.push((package.to_string(), vec![fingerprint])),
        }
    }
    apps
}
