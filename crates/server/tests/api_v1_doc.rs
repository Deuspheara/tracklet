//! The committed description of the public API (`docs/api/v1.openapi.json`) is the server's,
//! and it describes every `/api/v1` route the server's source declares (ADR 0027).
//!
//! Needs no database: it reads the description and the source files.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const REGENERATE: &str = "run `cargo run -p server -- --openapi-v1 > docs/api/v1.openapi.json`";

#[test]
fn the_committed_v1_description_is_the_servers() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/api/v1.openapi.json"
    );
    let committed = std::fs::read_to_string(path).unwrap_or_default();
    assert!(
        committed == server::api_doc::openapi_v1_json(),
        "docs/api/v1.openapi.json is not what the server describes: {REGENERATE}"
    );
}

#[test]
fn every_v1_route_is_described() {
    let doc: serde_json::Value =
        serde_json::from_str(&server::api_doc::openapi_v1_json()).expect("the description is JSON");
    let described: BTreeSet<(String, String)> = doc["paths"]
        .as_object()
        .expect("paths")
        .iter()
        .flat_map(|(path, item)| {
            let methods = item.as_object().expect("a path item").keys().cloned();
            methods.map(move |m| (m, path.clone()))
        })
        .collect();
    let mut declared = BTreeSet::new();
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for file in rust_files(&src) {
        let text = std::fs::read_to_string(&file).expect("a source file");
        declared.extend(v1_routes(&text));
    }
    assert!(
        declared.len() >= 50,
        "found only {} routes: the scan no longer reads the source",
        declared.len()
    );
    let missing: Vec<_> = declared.difference(&described).collect();
    assert!(
        missing.is_empty(),
        "routes without a #[utoipa::path] listed in api_doc.rs: {missing:?}; then {REGENERATE}"
    );
    let extra: Vec<_> = described.difference(&declared).collect();
    assert!(extra.is_empty(), "described but not routed: {extra:?}");
}

fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    for entry in std::fs::read_dir(dir).expect("a source directory") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            out.extend(rust_files(&path));
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
    out
}

/// The (method, path) pairs of the `.route("/api/v1…", …)` calls in `text`.
fn v1_routes(text: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    let mut rest = text;
    while let Some(at) = rest.find(".route(") {
        rest = &rest[at + ".route(".len()..];
        let call = &rest[..closing(rest)];
        let Some(path) = call.trim_start().strip_prefix('"') else {
            continue;
        };
        let path = &path[..path.find('"').expect("a closed string")];
        if !path.starts_with("/api/v1") {
            continue;
        }
        for method in ["get", "post", "put", "patch", "delete"] {
            let opening = format!("{method}(");
            // `get(` itself, not the end of a longer name.
            let routed = call.match_indices(&opening).any(|(i, _)| {
                call[..i]
                    .chars()
                    .last()
                    .is_none_or(|c| !(c.is_alphanumeric() || c == '_'))
            });
            if routed {
                out.push((method.to_string(), path.to_string()));
            }
        }
    }
    out
}

/// Where the call whose arguments start `text` closes.
fn closing(text: &str) -> usize {
    let mut depth = 1;
    for (i, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
    }
    text.len()
}
