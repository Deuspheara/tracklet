//! The Claude Messages API over HTTP (Anthropic has no Rust SDK): one turn of a conversation.
//!
//! The rules the runs depend on: earlier replies are sent back exactly as they came (reasoning
//! blocks are tied to the conversation that made them), the tools are listed the same way every
//! turn, tool use cannot be forced, effort is set explicitly, reasoning is asked for in
//! summary, replies are streamed so that they can be watched, and a declined request is retried
//! by the API on its fallback model.
//! Owns: `turn`, `Request`, `Reply`, `ModelError`, `TIMEOUT`.
//! Not allowed: logging a key or a message; rewriting history.
use super::spend::{self, Spent};
use super::stream::Assembly;
use crate::config::ModelConfig;
use serde_json::{Value as J, json};
use std::time::Duration;
use tokio::sync::watch;

/// The version of the API spoken.
const API_VERSION: &str = "2026-10-21";
/// Lets a request the model's safety rules decline be run again on a fallback model.
const FALLBACKS: &str = "server-side-fallback-2026-07-01";
/// Room for a turn, thinking included.
const MAX_TOKENS: u32 = 16_000;
/// How hard the model thinks.
const EFFORT: &str = "medium";
/// A turn may take this long.
pub const TIMEOUT: Duration = Duration::from_secs(9 * 60);

pub struct Request<'a> {
    pub system: &'a str,
    /// Name, description and input schema of every tool, in a fixed order.
    pub tools: &'a [J],
    pub messages: &'a [J],
    /// Give up after this long.
    pub timeout: Duration,
    /// Told what the reply holds so far, while it arrives.
    pub watched: Option<watch::Sender<Vec<J>>>,
}

#[derive(Debug)]
pub struct Reply {
    /// The content blocks, as received.
    pub content: Vec<J>,
    /// The model that answered.
    pub model: String,
    pub stop_reason: String,
    pub usage: J,
    /// What it used and cost.
    pub spent: Spent,
}

#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("the model API asks to wait {}s", .0.as_secs())]
    Wait(Duration),
    #[error("{0}")]
    Unavailable(String),
    /// The request will be refused however often it is sent.
    #[error("{0}")]
    Rejected(String),
}

pub async fn turn(
    client: &reqwest::Client,
    config: &ModelConfig,
    request: Request<'_>,
) -> Result<Reply, ModelError> {
    let body = json!({
        "model": config.model,
        "max_tokens": MAX_TOKENS,
        "system": request.system,
        "tools": request.tools,
        "messages": request.messages,
        "output_config": { "effort": EFFORT },
        // A summary of the reasoning, to show; the blocks are kept and sent back as they came.
        "thinking": { "type": "adaptive", "display": "summarized" },
        "stream": true,
        "fallbacks": "default",
        // The API places the cache mark at the end of what is sent each time.
        "cache_control": { "type": "ephemeral" },
    });
    let sent = client
        .post(format!("{}/v1/messages", config.api_url))
        .header("x-api-key", &config.api_key)
        .header("anthropic-version", API_VERSION)
        .header("anthropic-beta", FALLBACKS)
        .timeout(request.timeout)
        .json(&body)
        .send()
        .await;
    let response =
        sent.map_err(|e| ModelError::Unavailable(format!("the model API: {}", e.without_url())))?;
    let status = response.status();
    let wait = response
        .headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .map(Duration::from_secs);
    let streamed = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("text/event-stream"));
    let answer: J = if streamed && status.is_success() {
        read(response, request.watched).await?
    } else {
        response.json().await.unwrap_or(J::Null)
    };
    if status.as_u16() == 429 {
        return Err(ModelError::Wait(wait.unwrap_or(Duration::from_secs(60))));
    }
    if status.is_server_error() {
        return Err(ModelError::Unavailable(format!(
            "the model API answered {status}"
        )));
    }
    if !status.is_success() {
        let said: String = answer["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .chars()
            .take(300)
            .collect();
        return Err(ModelError::Rejected(format!(
            "the model API answered {status}: {said}"
        )));
    }
    let content = answer["content"]
        .as_array()
        .cloned()
        .ok_or_else(|| ModelError::Unavailable("the model sent no content".into()))?;
    let answered = answer["model"].as_str().unwrap_or_default().to_string();
    Ok(Reply {
        content,
        spent: spend::spent(&answer["usage"], &config.model, &answered),
        model: answered,
        stop_reason: answer["stop_reason"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        usage: answer["usage"].clone(),
    })
}

/// A streamed reply, read to its end.
async fn read(
    mut response: reqwest::Response,
    watched: Option<watch::Sender<Vec<J>>>,
) -> Result<J, ModelError> {
    let mut assembly = Assembly::default();
    loop {
        let piece = response
            .chunk()
            .await
            .map_err(|e| ModelError::Unavailable(format!("the model API: {}", e.without_url())))?;
        let Some(piece) = piece else { break };
        assembly
            .take(&piece)
            .map_err(|(kind, said)| match kind.as_str() {
                "rate_limit_error" => ModelError::Wait(Duration::from_secs(60)),
                "invalid_request_error" => ModelError::Rejected(format!("the model API: {said}")),
                _ => ModelError::Unavailable(format!("the model API: {kind} {said}")),
            })?;
        if let Some(watched) = &watched {
            watched.send_replace(assembly.so_far());
        }
    }
    if !assembly.ended {
        return Err(ModelError::Unavailable(
            "the model's reply broke off".into(),
        ));
    }
    Ok(assembly.whole())
}
