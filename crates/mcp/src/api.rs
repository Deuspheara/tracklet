//! Where tool calls go: a server over HTTP (the stdio program), or a server's own routes (its
//! `/mcp` endpoint). Either way each call carries the caller's token and is checked like any
//! other API request.
//! Owns: `Api`, `ApiRequest`, `ApiReply`, `HttpApi`. Entry points: `Tracklet::call`.
use serde_json::Value;
use std::future::Future;
use std::pin::Pin;

#[derive(Debug)]
pub struct ApiRequest {
    pub method: reqwest::Method,
    /// Path with its segments already encoded.
    pub path: String,
    pub query: Vec<(String, String)>,
    pub body: Option<Value>,
}

/// `(status, body)`, or why the server could not be asked.
pub type ApiReply = Pin<Box<dyn Future<Output = Result<(u16, String), String>> + Send>>;

pub trait Api: Send + Sync + 'static {
    fn send(&self, request: ApiRequest) -> ApiReply;
}

pub struct HttpApi {
    pub http: reqwest::Client,
    /// Base URL without a trailing slash.
    pub base: String,
    pub token: String,
}

impl Api for HttpApi {
    fn send(&self, r: ApiRequest) -> ApiReply {
        let mut req = self
            .http
            .request(r.method, format!("{}{}", self.base, r.path))
            .bearer_auth(&self.token);
        if !r.query.is_empty() {
            req = req.query(&r.query);
        }
        if let Some(body) = r.body {
            req = req.json(&body);
        }
        Box::pin(async move {
            let response = req.send().await.map_err(|e| e.to_string())?;
            let status = response.status().as_u16();
            Ok((status, response.text().await.unwrap_or_default()))
        })
    }
}
