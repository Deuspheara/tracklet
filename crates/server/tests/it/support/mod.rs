//! Test support for `signin.rs`: one server replica on a `sqlx::test` pool, an in-process SMTP
//! sink that keeps what the server sends, and a sync socket.
// Each test binary uses its own part of this.
#![allow(dead_code)]
use bus::MemoryBus;
use futures::{SinkExt, StreamExt};
use model::SCHEMA_HASH;
use protocol::*;
use serde_json::{Value as J, json};
use server::{config::Config, config::SmtpTls, router, state_from_pool};
use sqlx::PgPool;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::Mutex;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use tokio_tungstenite::tungstenite::Message;
use uuid::Uuid;

#[derive(Debug)]
pub struct Sent {
    pub to: String,
    pub body: String,
    /// The header lines, as sent.
    pub headers: Vec<String>,
}

impl Sent {
    /// The line of a sign-in mail that holds the code: `ABCD-EFGH`, or six digits.
    pub fn code(&self) -> String {
        self.body
            .lines()
            .map(str::trim)
            .find(|l| {
                (l.len() == 9 && l.as_bytes()[4] == b'-')
                    || (l.len() == 6 && l.bytes().all(|b| b.is_ascii_digit()))
            })
            .unwrap_or_else(|| panic!("no code in {}", self.body))
            .to_string()
    }

    /// The first secret starting with `prefix`.
    pub fn token(&self, prefix: &str) -> String {
        let at = self
            .body
            .find(prefix)
            .unwrap_or_else(|| panic!("no {prefix} in {}", self.body));
        self.body[at..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect()
    }
}

pub struct Mailbox(Mutex<UnboundedReceiver<Sent>>);

impl Mailbox {
    pub async fn next(&self) -> Sent {
        tokio::time::timeout(Duration::from_secs(10), async {
            self.0.lock().await.recv().await.expect("sink alive")
        })
        .await
        .expect("a mail arrives")
    }

    /// Nothing else is on its way.
    pub async fn none(&self) {
        let got = tokio::time::timeout(Duration::from_millis(300), async {
            self.0.lock().await.recv().await
        })
        .await;
        assert!(got.is_err(), "unexpected mail: {got:?}");
    }
}

/// Enough of SMTP to take a message.
async fn smtp_sink() -> (u16, Mailbox) {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    let (tx, rx) = unbounded_channel();
    tokio::spawn(async move {
        while let Ok((sock, _)) = l.accept().await {
            let tx = tx.clone();
            tokio::spawn(async move {
                let (read, mut write) = sock.into_split();
                let mut lines = BufReader::new(read).lines();
                let mut to = String::new();
                let _ = write.write_all(b"220 sink\r\n").await;
                while let Ok(Some(line)) = lines.next_line().await {
                    let upper = line.to_ascii_uppercase();
                    let reply: &[u8] = if upper.starts_with("RCPT TO:") {
                        to = line[8..].trim().trim_matches(['<', '>']).to_string();
                        b"250 ok\r\n"
                    } else if upper == "DATA" {
                        let _ = write.write_all(b"354 go\r\n").await;
                        let mut data = vec![];
                        while let Ok(Some(l)) = lines.next_line().await {
                            if l == "." {
                                break;
                            }
                            data.push(l.strip_prefix('.').map(str::to_string).unwrap_or(l));
                        }
                        let ends = data.iter().position(String::is_empty).unwrap_or(0);
                        let _ = tx.send(Sent {
                            to: to.clone(),
                            body: body_of(&data),
                            headers: data[..ends].to_vec(),
                        });
                        b"250 stored\r\n"
                    } else if upper == "QUIT" {
                        let _ = write.write_all(b"221 bye\r\n").await;
                        break;
                    } else {
                        b"250 ok\r\n"
                    };
                    if write.write_all(reply).await.is_err() {
                        break;
                    }
                }
            });
        }
    });
    (port, Mailbox(Mutex::new(rx)))
}

/// The text of a mail: of a multipart one, its first (plain text) part.
fn body_of(lines: &[String]) -> String {
    let split = lines.iter().position(String::is_empty).unwrap_or(0);
    let boundary = lines.iter().take(lines.len()).find_map(|h| {
        let at = h.find("boundary=\"")? + "boundary=\"".len();
        Some(format!("--{}", h[at..].trim_end_matches('"')))
    });
    if let Some(mark) = boundary {
        let mut parts = lines.split(|l| l.starts_with(&mark));
        return body_of(parts.nth(1).expect("a first part"));
    }
    let quoted = lines[..split]
        .iter()
        .any(|h| h.to_ascii_lowercase().contains("quoted-printable"));
    let body = &lines[(split + 1).min(lines.len())..];
    if !quoted {
        return body.join("\n");
    }
    let mut out = Vec::new();
    for line in body {
        let (line, soft) = match line.strip_suffix('=') {
            Some(l) => (l, true),
            None => (line.as_str(), false),
        };
        let b = line.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'=' && i + 2 < b.len() {
                out.push(u8::from_str_radix(&line[i + 1..i + 3], 16).unwrap());
                i += 3;
            } else {
                out.push(b[i]);
                i += 1;
            }
        }
        if !soft {
            out.push(b'\n');
        }
    }
    String::from_utf8(out).unwrap()
}

pub fn text(v: &J) -> String {
    v.as_str()
        .unwrap_or_else(|| panic!("not a string: {v}"))
        .to_string()
}

pub struct Srv {
    pub base: String,
    pub http: reqwest::Client,
    pub state: server::state::AppState,
}

/// A production-like server (no development login) mailing into a sink.
pub async fn server(pool: PgPool, tweak: impl FnOnce(&mut Config)) -> (Srv, Mailbox) {
    let (port, mail) = smtp_sink().await;
    let srv = replica(pool, |c| {
        c.smtp.port = port;
        tweak(c);
    })
    .await;
    (srv, mail)
}

pub async fn replica(pool: PgPool, tweak: impl FnOnce(&mut Config)) -> Srv {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    // Nothing from the developer's environment: every setting is the test's.
    let mut cfg = Config::from_vars(|_| None);
    cfg.public_url = base.clone();
    cfg.smtp.host = "127.0.0.1".into();
    cfg.smtp.tls = SmtpTls::None;
    cfg.rate_limit_per_sec = 10_000.0;
    tweak(&mut cfg);
    let state = state_from_pool(cfg, pool, Arc::new(MemoryBus::new()), None).unwrap();
    let app = router(state.clone());
    tokio::spawn(async move {
        axum::serve(l, app.into_make_service_with_connect_info::<SocketAddr>())
            .await
            .unwrap()
    });
    Srv {
        base,
        http: reqwest::Client::new(),
        state,
    }
}

impl Srv {
    pub async fn call(
        &self,
        method: reqwest::Method,
        path: &str,
        tok: Option<&str>,
        body: Option<J>,
    ) -> (u16, J) {
        let mut r = self.http.request(method, format!("{}{path}", self.base));
        if let Some(t) = tok {
            r = r.bearer_auth(t);
        }
        if let Some(b) = body {
            r = r.json(&b);
        }
        let resp = r.send().await.unwrap();
        (resp.status().as_u16(), resp.json().await.unwrap_or(J::Null))
    }

    async fn post(&self, path: &str, body: J) -> (u16, J) {
        self.call(reqwest::Method::POST, path, None, Some(body))
            .await
    }

    pub async fn request_link(&self, email: &str) -> (u16, J) {
        self.post("/auth/magic-link", json!({ "email": email }))
            .await
    }

    /// As a proxy that saw the client at `forwarded` would pass it on.
    pub async fn request_link_from(&self, email: &str, forwarded: &str) -> (u16, J) {
        let r = self
            .http
            .post(format!("{}/auth/magic-link", self.base))
            .header("x-forwarded-for", forwarded)
            .json(&json!({ "email": email }))
            .send()
            .await
            .unwrap();
        (r.status().as_u16(), r.json().await.unwrap_or(J::Null))
    }

    pub async fn verify_code(&self, email: &str, code: &str) -> (u16, J) {
        self.post("/auth/verify", json!({ "email": email, "code": code }))
            .await
    }

    pub async fn verify_token(&self, token: &str) -> (u16, J) {
        self.post("/auth/verify", json!({ "token": token })).await
    }

    /// The whole flow: ask, read the mail, type the code. Returns the session token.
    pub async fn sign_in(&self, mail: &Mailbox, email: &str) -> String {
        assert_eq!(self.request_link(email).await.0, 200);
        let sent = mail.next().await;
        let (s, j) = self.verify_code(email, &sent.code()).await;
        assert_eq!(s, 200, "{j}");
        text(&j["session_token"])
    }

    /// A connected client whose history ends at `tip`.
    pub async fn live_socket(&self, ws: Uuid, token: &str, tip: i64) -> Socket {
        let url = format!(
            "{}/sync/ws?workspace={ws}",
            self.base.replace("http://", "ws://")
        );
        let (mut socket, _) = tokio_tungstenite::connect_async(url).await.unwrap();
        let codec = Codec::default();
        let hello = ClientMsg::Hello {
            protocol_version: PROTOCOL_VERSION,
            schema_hash: SCHEMA_HASH,
            token: token.into(),
            client_id: Uuid::now_v7(),
            last_sync_id: tip,
        };
        socket
            .send(Message::Binary(codec.encode(&hello).unwrap().into()))
            .await
            .unwrap();
        let mut s = Socket { socket, codec };
        loop {
            match s.next(Duration::from_secs(5)).await {
                Some(ServerMsg::Live { .. }) => return s,
                Some(ServerMsg::Reject { reason, .. }) => panic!("rejected: {reason:?}"),
                Some(_) => {}
                None => panic!("closed before going live"),
            }
        }
    }
}

pub struct Socket {
    socket: tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >,
    codec: Codec,
}

impl Socket {
    /// The next message; `None` once the connection is closed or silent for `wait`.
    async fn next(&mut self, wait: Duration) -> Option<ServerMsg> {
        loop {
            match tokio::time::timeout(wait, self.socket.next()).await {
                Ok(Some(Ok(Message::Binary(b)))) => return Some(self.codec.decode(&b).unwrap()),
                Ok(Some(Ok(_))) => {}
                _ => return None,
            }
        }
    }

    /// Send `ops` as one transaction; the server's answer to it.
    pub async fn transact(&mut self, ops: Vec<protocol::Op>) -> ServerMsg {
        let tx = sync_server::transaction(ops);
        let tx_id = tx.tx_id;
        let frame = self.codec.encode(&ClientMsg::Tx(tx)).unwrap();
        self.socket
            .send(Message::Binary(frame.into()))
            .await
            .unwrap();
        loop {
            match self.next(Duration::from_secs(5)).await {
                Some(m @ (ServerMsg::Ack { .. } | ServerMsg::Nack { .. })) => {
                    let (ServerMsg::Ack { tx_id: of, .. } | ServerMsg::Nack { tx_id: of, .. }) = m
                    else {
                        unreachable!()
                    };
                    if of == tx_id {
                        return m;
                    }
                }
                Some(_) => {}
                None => panic!("no answer to the transaction"),
            }
        }
    }

    /// Send all of `txs` without waiting; as many answers, in the order they came.
    pub async fn pipeline(&mut self, txs: &[protocol::Transaction]) -> Vec<ServerMsg> {
        self.send_all(txs).await;
        let mut answers = vec![];
        while answers.len() < txs.len() {
            match self.answer().await {
                Some(m) => answers.push(m),
                None => panic!("{} answers of {}", answers.len(), txs.len()),
            }
        }
        answers
    }

    pub async fn send_all(&mut self, txs: &[protocol::Transaction]) {
        for tx in txs {
            let frame = self.codec.encode(&ClientMsg::Tx(tx.clone())).unwrap();
            self.socket
                .send(Message::Binary(frame.into()))
                .await
                .unwrap();
        }
    }

    /// The next answer to a transaction; `None` once the connection is closed. Panics when it
    /// stays open and silent.
    pub async fn answer(&mut self) -> Option<ServerMsg> {
        loop {
            let frame = tokio::time::timeout(Duration::from_secs(10), self.socket.next())
                .await
                .expect("no answer, and the connection is still open");
            match frame {
                Some(Ok(Message::Binary(b))) => {
                    let m = self.codec.decode::<ServerMsg>(&b).unwrap();
                    if matches!(m, ServerMsg::Ack { .. } | ServerMsg::Nack { .. }) {
                        return Some(m);
                    }
                }
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return None,
                Some(Ok(_)) => {}
            }
        }
    }

    pub async fn rejected_within(&mut self, wait: Duration, why: RejectReason) -> bool {
        while let Some(m) = self.next(wait).await {
            if let ServerMsg::Reject { reason, .. } = m {
                return reason == why;
            }
        }
        false
    }
}
