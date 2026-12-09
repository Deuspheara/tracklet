//! The public API as a page anyone may read: `/docs`, with the description it is drawn from at
//! `/docs/openapi.json`. Connector directories ask for such a link.
//!
//! Both come from `api_doc::openapi_v1_json`, so they cannot say something else than the server
//! does. Unlike `public_pages` they speak for the program, not its operator: always published.
//! Owns: `routes`. Not allowed: database access, wording about a single route (that belongs to its
//! `#[utoipa::path]`).
use crate::{
    api_doc::openapi_v1_json, public_pages::escaped, public_pages::respond, state::AppState,
};
use axum::{Router, http::StatusCode, http::header, response::IntoResponse, routing::get};
use serde_json::Value;
use std::{collections::BTreeMap, sync::LazyLock};

static SPEC: LazyLock<String> = LazyLock::new(openapi_v1_json);
static BODY: LazyLock<String> =
    LazyLock::new(|| body(&serde_json::from_str(&SPEC).expect("the description is JSON")));

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/docs",
            get(async || respond(StatusCode::OK, "API", &BODY).into_response()),
        )
        .route(
            "/docs/openapi.json",
            get(async || ([(header::CONTENT_TYPE, "application/json")], SPEC.as_str())),
        )
}

/// Escaped text, with what stood between backticks shown as code.
fn prose(text: &Value) -> String {
    let text = escaped(text.as_str().unwrap_or_default());
    let parts: Vec<&str> = text.split('`').collect();
    if parts.len().is_multiple_of(2) {
        return text;
    }
    parts
        .iter()
        .enumerate()
        .map(|(i, part)| match i % 2 {
            0 => (*part).to_string(),
            _ => format!("<code>{part}</code>"),
        })
        .collect()
}

fn item(name: &str, required: bool, note: &Value) -> String {
    let required = if required { " (required)" } else { "" };
    format!(
        "<li><code>{}</code>{required} {}</li>",
        escaped(name),
        prose(note)
    )
}

/// What a call takes: its parameters, then the fields of its JSON body.
fn inputs(doc: &Value, operation: &Value) -> String {
    let mut out: String = operation["parameters"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| {
            item(
                p["name"].as_str().unwrap_or_default(),
                p["required"] == true,
                &p["description"],
            )
        })
        .collect();
    let body = &operation["requestBody"]["content"]["application/json"]["schema"]["$ref"];
    let schema = body
        .as_str()
        .and_then(|r| doc.pointer(r.trim_start_matches('#')));
    if let Some(schema) = schema {
        let required = schema["required"].as_array();
        for (name, field) in schema["properties"].as_object().into_iter().flatten() {
            let needed = required.is_some_and(|r| r.iter().any(|n| n == name.as_str()));
            out += &item(name, needed, &field["description"]);
        }
    }
    if out.is_empty() {
        return out;
    }
    format!("<ul>{out}</ul>")
}

fn body(doc: &Value) -> String {
    let mut groups: BTreeMap<&str, String> = BTreeMap::new();
    for (path, methods) in doc["paths"].as_object().into_iter().flatten() {
        for (method, operation) in methods.as_object().into_iter().flatten() {
            let group = operation["tags"][0].as_str().unwrap_or("other");
            *groups.entry(group).or_default() += &format!(
                "<h3><code>{} {}</code></h3><p>{}</p>{}",
                method.to_uppercase(),
                escaped(path),
                prose(&operation["summary"]),
                inputs(doc, operation),
            );
        }
    }
    let mut out = String::from(
        "<p>The JSON API that agents, scripts and connected apps call. Send a personal or agent \
API key, or an OAuth access token, as <code>Authorization: Bearer &lt;token&gt;</code>. A refused \
call answers with <code>{\"error\": \"…\"}</code>: 401 without a valid token, 403 when the token \
may not do it.</p><p>The full description, with every answer, is the \
<a href=\"docs/openapi.json\">OpenAPI file</a>.</p>",
    );
    for (group, operations) in groups {
        out += &format!("<h2>{}</h2>{operations}", escaped(group));
    }
    out
}
