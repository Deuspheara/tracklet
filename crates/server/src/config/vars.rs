//! Small readers shared by every settings group: lists, numbers, flags, base64 files.
//!
//! Owns: how one environment value becomes a typed value. Must not: know any setting by name.
use base64::Engine;

/// Comma or space separated values.
pub(super) fn list(value: Option<String>) -> Vec<String> {
    value
        .map(|v| {
            v.split([',', ' ', ';'])
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

pub(super) fn parse_num<T: std::str::FromStr>(v: Option<String>, default: T) -> T {
    v.and_then(|p| p.trim().parse().ok()).unwrap_or(default)
}

/// A key file given in base64, as an environment variable holds one. Text that is none reads as
/// empty, which the start then refuses by name.
pub(super) fn decoded(name: &str, value: &str) -> String {
    let compact: String = value.split_whitespace().collect();
    base64::engine::general_purpose::STANDARD
        .decode(compact)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_else(|| {
            tracing::error!("{name} is not a file in base64");
            String::new()
        })
}

pub(super) fn flag(v: Option<String>) -> bool {
    v.is_some_and(|v| v == "1" || v == "true")
}
