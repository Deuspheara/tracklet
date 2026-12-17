//! The one Tracklet issue of a Sentry issue, made when there is none yet.
//!
//! Owns: what `create` puts in the issue, and making it only once.
//! Not allowed: taking a status, a host or an address from a body.
use super::links;
use super::request::*;
use super::*;

fn again() -> Response {
    say(StatusCode::SERVICE_UNAVAILABLE, "Try again.")
}

/// The issue as Sentry's request describes it.
#[allow(clippy::result_large_err)]
fn described(sentry: &Sentry, a: &Asked, team: Uuid) -> Result<NewIssue, Response> {
    let link = sentry.issue_url(&a.at.org, &a.issue).unwrap_or_default();
    let title = field(&a.fields, "title", 250);
    let title = if title.is_empty() {
        "Sentry issue".to_string()
    } else {
        title
    };
    let mut description = field(&a.fields, "description", 4000);
    if !description.is_empty() {
        description.push_str("\n\n");
    }
    description.push_str(&format!("From Sentry: {link} (by {})", a.actor));
    serde_json::from_value(json!({
        "team": team.to_string(), "title": title, "description": description,
    }))
    .map_err(|_| say(StatusCode::BAD_REQUEST, "That issue could not be read."))
}

/// One issue per Sentry issue, however often Sentry asks: under a lock, the one made before.
#[allow(clippy::result_large_err)]
pub(super) async fn once(
    st: &AppState,
    sentry: &Sentry,
    ctx: &sync_server::AuthCtx,
    view: &api::View,
    a: &Asked,
    team: Uuid,
) -> Result<Uuid, Response> {
    let key = format!("sentry-create:{}:{}", a.at.id, a.issue);
    let mut lock = links::lock(&st.pg, &key).await.map_err(|_| again())?;
    let id = match links::made(&mut lock, a).await {
        Some(id) => id,
        None => {
            let new = described(sentry, a, team)?;
            let id = api::create_in(st, ctx, view, new, a.at.by)
                .await
                .map_err(|e| {
                    tracing::warn!(ws = %a.at.ws, error = %e.1, "an issue from Sentry was refused");
                    say(
                        StatusCode::UNPROCESSABLE_ENTITY,
                        "Tracklet refused this issue.",
                    )
                })?;
            crate::outside::mark(st, a.at.ws, id)
                .await
                .map_err(|_| again())?;
            links::keep_made(&mut lock, a, id)
                .await
                .map_err(|_| again())?;
            id
        }
    };
    lock.commit().await.map_err(|_| again())?;
    Ok(id)
}
