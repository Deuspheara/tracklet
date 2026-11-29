//! A stand-in for a push service: it records what it is sent and answers as a test says.
use axum::{Router, body::Bytes, extract::State, http::HeaderMap, http::StatusCode, http::Uri};
use parking_lot::Mutex;
use serde_json::Value;
use std::sync::Arc;

pub struct Seen {
    pub path: String,
    pub headers: HeaderMap,
    pub body: String,
}

impl Seen {
    pub fn header(&self, name: &str) -> String {
        self.headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_string()
    }
}

type Answer = Arc<dyn Fn(&Seen) -> (u16, Value) + Send + Sync>;
type Log = Arc<Mutex<Vec<Seen>>>;

async fn answer(
    State((log, says)): State<(Log, Answer)>,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> (StatusCode, String) {
    let seen = Seen {
        path: uri.path().to_string(),
        headers,
        body: String::from_utf8_lossy(&body).into_owned(),
    };
    let (status, value) = says(&seen);
    log.lock().push(seen);
    let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    (status, value.to_string())
}

/// Listen on a port of this machine; gives the address and what arrives.
pub async fn serve(says: impl Fn(&Seen) -> (u16, Value) + Send + Sync + 'static) -> (String, Log) {
    let log: Log = Arc::default();
    let app = Router::new()
        .fallback(answer)
        .with_state((log.clone(), Arc::new(says) as Answer));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (base, log)
}
