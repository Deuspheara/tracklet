//! A mail server that stops answering must not keep a send waiting for ever.
use server::config::{SmtpConfig, SmtpTls};
use server::mail::{Mailer, test_message};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

/// A mail server that falls silent at `stall`: the greeting, the end of the message, or QUIT.
async fn server(stall: &'static str) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let (read, mut write) = socket.into_split();
        let mut lines = BufReader::new(read).lines();
        if stall != "greeting" {
            write.write_all(b"220 ready\r\n").await.unwrap();
        }
        let mut in_message = false;
        while let Ok(Some(line)) = lines.next_line().await {
            let reply = if in_message {
                if line != "." {
                    continue;
                }
                in_message = false;
                if stall == "message" {
                    continue;
                }
                "250 queued"
            } else if line.starts_with("DATA") {
                in_message = true;
                "354 go on"
            } else if stall == "greeting" || (line == "QUIT" && stall == "quit") {
                continue;
            } else {
                "250 ok"
            };
            write
                .write_all(format!("{reply}\r\n").as_bytes())
                .await
                .unwrap();
        }
    });
    port
}

fn mailer(port: u16) -> Mailer {
    Mailer::new(&config(port)).unwrap()
}

fn config(port: u16) -> SmtpConfig {
    SmtpConfig {
        host: "127.0.0.1".into(),
        port,
        tls: SmtpTls::None,
        username: None,
        password: None,
        from: "Tracklet <no-reply@test.invalid>".into(),
        ca_file: None,
    }
}

#[tokio::test]
async fn a_silent_mail_server_ends_the_send_with_an_error() {
    for stall in ["greeting", "message", "quit"] {
        let mailer = mailer(server(stall).await).with_limit(Duration::from_secs(1));
        let send = mailer.send("ada@test.invalid", test_message("https://t.invalid"));
        let done = tokio::time::timeout(Duration::from_secs(10), send).await;
        let error = done.expect(stall).expect_err(stall);
        assert!(
            error.to_string().contains("did not answer"),
            "{stall}: {error}"
        );
    }
}

/// A server's reply can repeat the address it refuses.
#[tokio::test]
async fn a_refusal_is_reported_by_its_code_only() {
    for (greeting, said) in [
        ("554", "refused (SMTP 554)"),
        ("421", "refused for now (SMTP 421)"),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let line = format!("{greeting} no thanks, ada@test.invalid\r\n");
            socket.write_all(line.as_bytes()).await.unwrap();
            tokio::time::sleep(Duration::from_secs(5)).await;
        });
        let mailer = mailer(port);
        let send = mailer.send("ada@test.invalid", test_message("https://t.invalid"));
        let error = send.await.expect_err(greeting);
        let logged = format!("{error} {error:?}");
        assert!(error.to_string().contains(said), "{logged}");
        assert!(!logged.contains("ada@"), "{logged}");
    }
}

/// The fallback is asked when the main server fails, and not when it refuses the recipient.
#[tokio::test]
async fn a_failing_server_is_answered_by_the_fallback() {
    for (reply, delivered) in [("421", true), ("554", true), ("550", false)] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let line = format!("{reply} no\r\n");
            socket.write_all(line.as_bytes()).await.unwrap();
            tokio::time::sleep(Duration::from_secs(5)).await;
        });
        let other = config(server("never").await);
        let mailer = mailer(port).with_fallback(Some(&other)).unwrap();
        let send = mailer.send("ada@test.invalid", test_message("https://t.invalid"));
        assert_eq!(send.await.is_ok(), delivered, "{reply}");
    }
}
