//! Mails a code in the background, trying again when the mail server fails: the screen has
//! already said "sent".
//!
//! Owns: how often and how far apart a code mail is tried. A retry can mail the same code and
//! link twice, when the server took the mail and failed to say so; redeeming one spends both.
//!
//! Limits: a pending try keeps the whole message (address, code, link) in memory, through pauses
//! of 7.5 minutes in all (up to 11.5 with slow tries). A server stop or restart drops it, and
//! nothing is recorded: the mail is neither sent, counted nor logged as failed.
use super::store;
use crate::{
    AppState,
    mail::{Mail, SendError},
    mail_count,
};
use std::time::Duration;

/// Waits between tries. With a minute per try at most (`Mailer`), the last one has ended
/// within 12 of the 15 minutes a code lasts.
const PAUSES: [Duration; 3] = [
    Duration::from_secs(30),
    Duration::from_secs(120),
    Duration::from_secs(300),
];

/// Send the mail of the `magic_links` row `token_hash`, and count it once it is out.
pub(super) fn in_background(
    st: &AppState,
    to: String,
    message: Mail,
    token_hash: Vec<u8>,
    kind: mail_count::Kind,
) {
    let mailer = st.mailer.clone();
    let pg = st.pg.clone();
    tokio::spawn(async move {
        let done = retrying(
            &PAUSES,
            || mailer.send(&to, message.clone()),
            // When the question cannot be asked, the mail is tried.
            || async { store::still_wanted(&pg, &token_hash).await.unwrap_or(true) },
        )
        .await;
        match done {
            Ok(true) => mail_count::record(&pg, None, kind).await,
            // Used, expired or replaced by a newer one meanwhile.
            Ok(false) => {}
            // The address is left out of the log.
            Err(e) => {
                tracing::error!(error = %e, kind = kind.as_str(), "a code mail could not be sent")
            }
        }
    });
}

/// `Ok(true)` once `send` works, `Ok(false)` when the mail stopped being wanted between two
/// tries, and the last error when the tries are used up or the server refuses for good.
async fn retrying<S, W>(
    pauses: &[Duration],
    mut send: impl FnMut() -> S,
    mut wanted: impl FnMut() -> W,
) -> anyhow::Result<bool>
where
    S: Future<Output = anyhow::Result<()>>,
    W: Future<Output = bool>,
{
    let mut pauses = pauses.iter();
    loop {
        let error = match send().await {
            Ok(()) => return Ok(true),
            Err(e) => e,
        };
        let refused = error
            .downcast_ref::<SendError>()
            .is_some_and(|e| e.is_permanent());
        let Some(pause) = pauses.next().filter(|_| !refused) else {
            return Err(error);
        };
        tracing::warn!(error = %error, "a code mail will be tried again");
        tokio::time::sleep(*pause).await;
        if !wanted().await {
            return Ok(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[tokio::test]
    async fn a_failing_send_is_tried_again_and_gives_up_after_the_last_pause() {
        let pauses = [Duration::from_millis(1); 2];
        for (fails, expected, tries) in [(2, true, 3), (3, false, 3)] {
            let calls = AtomicUsize::new(0);
            let done = retrying(
                &pauses,
                || async {
                    if calls.fetch_add(1, Ordering::SeqCst) < fails {
                        anyhow::bail!("down");
                    }
                    Ok(())
                },
                || async { true },
            )
            .await;
            assert_eq!(done.is_ok(), expected);
            assert_eq!(calls.load(Ordering::SeqCst), tries);
        }
    }
}
