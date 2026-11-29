//! TLS set-up for https:// and wss:// servers: names the crypto provider for the whole process.
//! A build of the whole workspace can link two of them, and rustls then refuses to guess (the
//! sync connection would panic).
//!
//! Owns: `use_one_provider`. Entry points: called by `main` before anything connects.

/// Make aws-lc the process's provider (a second call changes nothing).
pub fn use_one_provider() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A secure address against something that is not a TLS server: an error, never a panic,
    /// which means the sync connection and the account calls can set TLS up in this build.
    #[test]
    fn the_build_speaks_tls() {
        use_one_provider();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            // Hang up on whoever calls.
            for stream in listener.incoming().flatten().take(2) {
                drop(stream);
            }
        });
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let socket = tokio_tungstenite::connect_async(format!("wss://127.0.0.1:{port}/")).await;
            let said = socket.expect_err("nothing speaks TLS there").to_string();
            assert!(!said.contains("TLS support not compiled in"), "{said}");
            let call = reqwest::Client::new()
                .get(format!("https://127.0.0.1:{port}/"))
                .send()
                .await;
            let error = call.expect_err("nothing speaks TLS there");
            assert!(!error.is_builder(), "{error:?}");
        });
    }
}
