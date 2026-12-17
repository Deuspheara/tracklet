//! What a failed send says about itself.
//!
//! Owns: `SendError`, the only form in which the mail library's failures leave `mail`.

/// Why the mail server or the connection to it failed a send: a class and the reply code, never
/// the server's words, which can name the recipient and these errors are logged.
#[derive(Debug)]
pub struct SendError {
    class: &'static str,
    code: Option<String>,
}

impl SendError {
    /// A 5xx reply: trying again gets the same answer.
    pub fn is_permanent(&self) -> bool {
        self.class == "refused"
    }

    /// The server would not take the recipient's address: another server is not asked.
    pub fn rejects_address(&self) -> bool {
        self.is_permanent() && matches!(self.code.as_deref(), Some("550" | "551" | "553"))
    }
}

impl From<lettre::transport::smtp::Error> for SendError {
    fn from(e: lettre::transport::smtp::Error) -> SendError {
        let class = if e.is_permanent() {
            "refused"
        } else if e.is_transient() {
            "refused for now"
        } else if e.is_timeout() {
            "timeout"
        } else if e.is_tls() {
            "TLS"
        } else if e.is_response() {
            "unreadable reply"
        } else if e.is_client() {
            "client"
        } else {
            "connection"
        };
        let code = e.status().map(|code| code.to_string());
        SendError { class, code }
    }
}

impl std::fmt::Display for SendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "mail send failed: {}", self.class)?;
        match &self.code {
            Some(code) => write!(f, " (SMTP {code})"),
            None => Ok(()),
        }
    }
}

impl std::error::Error for SendError {}
