//! The issue or the comment a mail becomes, written as its sender.
//!
//! Owns: the text of both. Not allowed: routes, SQL, or writing as anyone else.
use super::{Outcome, parse, parse::Inbound};
use crate::{api, error::*, state::*};
use model::ModelKind;
use serde_json::json;
use sync_server::AuthCtx;
use uuid::Uuid;

/// Longest issue title, in characters.
const MAX_TITLE: usize = 250;

/// The issue's description: the mail's text and what was left out.
fn description(mail: &Inbound, text: &str) -> String {
    let mut description = text.to_string();
    if mail.attachments > 0 {
        let s = if mail.attachments == 1 { "" } else { "s" };
        description.push_str(&format!(
            "\n\n_{} attachment{s} not imported._",
            mail.attachments
        ));
    }
    description.push_str("\n\n_Sent by email._");
    description
}

/// A new issue of `team`, when the sender reads it now.
pub(super) async fn issue(
    st: &AppState,
    ctx: &AuthCtx,
    v: &api::View,
    mail: &Inbound,
    team: Uuid,
) -> ApiResult<Outcome> {
    if v.get(ModelKind::Team, team).is_none() {
        return Ok(Outcome::NotAMember);
    }
    let text = parse::clip(mail.text.trim(), parse::MAX_TEXT);
    let new: api::NewIssue = serde_json::from_value(json!({
        "team": team.to_string(),
        "title": title_of(&mail.subject, text),
        "description": description(mail, text),
    }))
    .map_err(|_| ApiError::internal("issue"))?;
    match api::create_in(st, ctx, v, new, ctx.user_id).await {
        Ok(id) => {
            crate::outside::mark(st, ctx.workspace_id, id).await?;
            Ok(Outcome::Created)
        }
        Err(e) if e.0.is_client_error() => Ok(Outcome::Refused),
        Err(e) => Err(e),
    }
}

/// A comment on `issue`, when the sender reads it now.
pub(super) async fn comment(
    st: &AppState,
    ctx: &AuthCtx,
    v: &api::View,
    mail: &Inbound,
    issue: Uuid,
) -> ApiResult<Outcome> {
    let Some(row) = v.get(ModelKind::Issue, issue).cloned() else {
        return Ok(Outcome::NotAMember);
    };
    let words = parse::trim_reply(&mail.text);
    let words = parse::clip(&words, parse::MAX_TEXT);
    if words.is_empty() {
        return Ok(Outcome::Empty);
    }
    match api::comment_in(st, ctx, &row, words).await {
        Ok(id) => {
            crate::outside::mark(st, ctx.workspace_id, id).await?;
            Ok(Outcome::Commented)
        }
        Err(e) if e.0.is_client_error() => Ok(Outcome::Refused),
        Err(e) => Err(e),
    }
}

/// An issue's title from a mail: its subject, else its first line, on one line.
fn title_of(subject: &str, text: &str) -> String {
    let line = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
    let from_subject = line(subject);
    let title = if from_subject.is_empty() {
        line(text.lines().find(|l| !l.trim().is_empty()).unwrap_or(""))
    } else {
        from_subject
    };
    let title: String = title.chars().take(MAX_TITLE).collect();
    if title.is_empty() {
        "(no subject)".into()
    } else {
        title
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_of_takes_the_subject_or_the_first_line() {
        assert_eq!(title_of("  Login\r\n broken ", "x"), "Login broken");
        assert_eq!(title_of("", "\n\nFirst line\nSecond"), "First line");
        assert_eq!(title_of("", ""), "(no subject)");
        assert_eq!(title_of(&"é".repeat(400), "").chars().count(), MAX_TITLE);
    }
}
