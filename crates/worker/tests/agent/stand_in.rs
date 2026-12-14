//! A stand-in for the model API that answers from a script.
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::post;
use axum::{Json, Router};
use serde_json::{Value as J, json};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// What the stand-in answers next.
enum Next {
    /// Why it stopped, what it said and what it used.
    Reply(&'static str, J, J),
    Overloaded,
    /// Answers only after this long.
    Slow(Duration),
}

#[derive(Default)]
struct Script {
    next: VecDeque<Next>,
    /// Headers and body of every request.
    seen: Vec<(HeaderMap, J)>,
}

#[derive(Clone, Default)]
pub(crate) struct Model(Arc<Mutex<Script>>);

impl Model {
    pub(crate) async fn start(&self) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let app = Router::new()
            .route("/v1/messages", post(answer))
            .with_state(self.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        url
    }

    pub(crate) fn then(&self, stop_reason: &'static str, content: J) {
        let usage = json!({ "input_tokens": 100, "output_tokens": 20 });
        self.then_using(stop_reason, content, usage);
    }

    pub(crate) fn then_using(&self, stop_reason: &'static str, content: J, usage: J) {
        let next = Next::Reply(stop_reason, content, usage);
        self.0.lock().unwrap().next.push_back(next);
    }

    pub(crate) fn slow(&self, by: Duration) {
        self.0.lock().unwrap().next.push_back(Next::Slow(by));
    }

    pub(crate) fn overloaded(&self) {
        self.0.lock().unwrap().next.push_back(Next::Overloaded);
    }

    pub(crate) fn requests(&self) -> Vec<(HeaderMap, J)> {
        self.0.lock().unwrap().seen.clone()
    }
}

async fn answer(
    State(model): State<Model>,
    headers: HeaderMap,
    Json(body): Json<J>,
) -> axum::response::Response {
    let next = {
        let mut script = model.0.lock().unwrap();
        script.seen.push((headers, body));
        script.next.pop_front()
    };
    match next {
        Some(Next::Reply(stop_reason, content, usage)) => Json(json!({
            "model": "claude-opus-5-5",
            "stop_reason": stop_reason,
            "content": content,
            "usage": usage,
        }))
        .into_response(),
        Some(Next::Overloaded) => StatusCode::from_u16(529).unwrap().into_response(),
        Some(Next::Slow(by)) => {
            tokio::time::sleep(by).await;
            StatusCode::from_u16(529).unwrap().into_response()
        }
        None => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": { "message": "the script is over" } })),
        )
            .into_response(),
    }
}
