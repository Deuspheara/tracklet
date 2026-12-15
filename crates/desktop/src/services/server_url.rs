//! The server address a person types: normalised, and refused when it would send the session
//! token unencrypted to another machine.
//!
//! Owns: `DEFAULT_SERVER`, `normalize`, `is_local`, `host_of`. Pure functions.
//! Not allowed: gpui, state access.
use crate::i18n;

/// The server a person who names none signs in to: the development server of this machine,
/// unless the build says otherwise (`scripts/mac_release.sh` names the hosted one).
pub const DEFAULT_SERVER: &str = match option_env!("TRACKLET_DEFAULT_SERVER") {
    Some(server) => server,
    None => "http://localhost:8080",
};

/// Host (with port) of a normalised address.
pub fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split(['/', '?', '#']).next().unwrap_or(rest)
}

/// The host name alone: no port, no brackets.
fn name_of(url: &str) -> &str {
    let host = host_of(url);
    match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(v6),
        None => host.rsplit_once(':').map_or(host, |(h, _)| h),
    }
}

/// The address is this machine's.
pub fn is_local(url: &str) -> bool {
    let name = name_of(url);
    name.eq_ignore_ascii_case("localhost")
        || name
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

/// A configured address: plain HTTP to another machine is raised to HTTPS.
pub fn secured(url: String) -> String {
    match url.split_once("://") {
        Some((scheme, rest)) if scheme.eq_ignore_ascii_case("http") && !is_local(rest) => {
            format!("https://{rest}")
        }
        _ => url,
    }
}

/// `tracklet.example.com` -> `https://tracklet.example.com`; a bare local host gets `http`.
pub fn normalize(typed: &str) -> Result<String, &'static str> {
    let full = i18n::t(i18n::MAC_SERVICES_ENTER_FULL_URL);
    let s = typed.trim().trim_end_matches('/');
    if s.is_empty() || s.contains(char::is_whitespace) || s.contains(['?', '#', '@', '\\']) {
        return Err(full);
    }
    let (scheme, rest) = match s.split_once("://") {
        Some((scheme, rest)) => (Some(scheme.to_ascii_lowercase()), rest),
        None => (None, s),
    };
    if name_of(rest).is_empty() || rest.starts_with('/') {
        return Err(full);
    }
    match scheme.as_deref() {
        Some("https") => Ok(format!("https://{rest}")),
        Some("http") if is_local(rest) => Ok(format!("http://{rest}")),
        Some("http") => Err(i18n::t(i18n::MAC_SERVICES_USE_HTTPS_PLAIN_HTTP_IS_ONLY)),
        Some(_) => Err(full),
        None if is_local(rest) => Ok(format!("http://{rest}")),
        // A single word is more likely a typo than a host name.
        None if name_of(rest).contains('.') => Ok(format!("https://{rest}")),
        None => Err(full),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_completed_and_trimmed() {
        for (typed, want) in [
            (" https://t.example.com/ ", "https://t.example.com"),
            ("t.example.com", "https://t.example.com"),
            ("HTTPS://t.example.com:8443", "https://t.example.com:8443"),
            ("localhost:8090", "http://localhost:8090"),
            ("http://127.0.0.1:8080", "http://127.0.0.1:8080"),
            ("http://[::1]:8080", "http://[::1]:8080"),
            (
                "https://example.com/tracklet",
                "https://example.com/tracklet",
            ),
        ] {
            assert_eq!(normalize(typed).as_deref(), Ok(want), "{typed}");
        }
    }

    #[test]
    fn plain_http_to_another_machine_and_nonsense_are_refused() {
        for bad in [
            "",
            "tracklet",
            "ftp://t.example.com",
            "https://",
            "http://t.example.com",
            "http://localhost.evil.example",
            "http://192.168.1.4:8080",
            "https://user@evil.example",
            "https://a b.example",
            "https:///path",
        ] {
            assert!(normalize(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_configured_address_never_sends_plain_http_away() {
        for (given, want) in [
            ("http://t.example.com/a", "https://t.example.com/a"),
            ("HTTP://192.168.1.4:8080", "https://192.168.1.4:8080"),
            ("http://localhost:8080", "http://localhost:8080"),
            ("https://t.example.com", "https://t.example.com"),
        ] {
            assert_eq!(secured(given.into()), want);
        }
    }

    #[test]
    fn local_is_about_the_host_only() {
        assert!(is_local(DEFAULT_SERVER));
        assert!(!is_local("https://localhost.example.com"));
        assert!(!is_local("https://example.com/127.0.0.1"));
        assert_eq!(
            host_of("https://t.example.com:8443/x"),
            "t.example.com:8443"
        );
    }
}
