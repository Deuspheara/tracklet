//! The OpenAPI description of the public API, `/api/v1` (ADR 0027, "`/api/v1` as a contract").
//!
//! Built from the `#[utoipa::path]` annotations on the handlers of `api`, `api_agent`, `api_branch`, `api_checkpoint`,
//! `api_subscription`,
//! `api_projects`, `api_planning`, `ai::api` and `outgoing::subscriptions`. Committed as
//! `docs/api/v1.openapi.json`; regenerate it with `server --openapi-v1 > docs/api/v1.openapi.json`
//! (a test compares the two, and `scripts/api_compat.py` refuses what breaks callers, ADR 0024).
//! Every operation takes a bearer token (a personal or agent key, or an OAuth access token) and
//! may answer 401 (no valid token) or 403 (not allowed): `Refusals` adds those to each one.
//!
//! Owns: `openapi_v1_json`, `ErrorBody`. Not allowed: describing a route that is not served; a new
//! `/api/v1` route needs its annotation here too (the test `tests/it/api_v1_doc.rs` checks it).
use serde::Serialize;
use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa::openapi::{ContentBuilder, OpenApi as Document, Ref, ResponseBuilder};
use utoipa::{Modify, OpenApi, ToSchema};

/// The body of every refused request.
#[derive(Serialize, ToSchema)]
pub struct ErrorBody {
    pub error: String,
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Tracklet public API",
        version = "1",
        description = "The JSON API that agents, scripts and connected apps call with a bearer token."
    ),
    paths(
        crate::api::workspace::teams,
        crate::api::workspace::labels,
        crate::api::workspace::statuses,
        crate::api::workspace::members,
        crate::api::issues::search_issues,
        crate::api::issues::create_issue,
        crate::api::issues::get_issue,
        crate::api::issues::update_issue,
        crate::api_bulk::bulk_update,
        crate::api::issues::add_comment,
        crate::api::issues::move_state,
        crate::api::workspace::me,
        crate::api::issues::delegated,
        crate::api_branch::set_branch,
        crate::api_branch::clear_branch,
        crate::api_checkpoint::set_checkpoint,
        crate::api_checkpoint::clear_checkpoint,
        crate::api_subscription::set_subscription,
        crate::api_subscription::clear_subscription,
        crate::api_changes::project_changes,
        crate::api_description::list_versions,
        crate::api_description::get_version,
        crate::api_agent::add_relation,
        crate::api_agent::remove_relation,
        crate::api_agent::archive,
        crate::api_agent::trash,
        crate::api_agent::update_project,
        crate::api_agent::project_updates,
        crate::api_agent::post_update,
        crate::api_agent::read_attachment,
        crate::api_projects::projects,
        crate::api_projects::create_project,
        crate::api_projects::create_label,
        crate::api_projects::milestones::create,
        crate::api_projects::milestones::update,
        crate::api_projects::milestones::remove,
        crate::api_projects::initiatives::initiatives,
        crate::api_projects::initiatives::create,
        crate::api_projects::initiatives::add_project,
        crate::api_projects::initiatives::update,
        crate::api_projects::initiatives::remove_project,
        crate::api_projects::initiatives::updates,
        crate::api_projects::initiatives::post_update,
        crate::api_planning::cycles::cycles,
        crate::api_planning::cycles::create,
        crate::api_planning::cycles::update,
        crate::api_planning::cycles::remove,
        crate::api_planning::views::views,
        crate::api_planning::views::create,
        crate::api_planning::views::update,
        crate::api_planning::views::remove,
        crate::api_planning::dashboards::dashboards,
        crate::api_planning::dashboards::create,
        crate::api_planning::dashboards::update,
        crate::api_planning::dashboards::remove,
        crate::api_planning::dashboard_preview::options,
        crate::api_planning::dashboard_preview::preview,
        crate::api_planning::documents::documents,
        crate::api_planning::documents::create,
        crate::api_planning::documents::read,
        crate::api_planning::documents::update,
        crate::api_planning::documents::archive,
        crate::ai::api::call_tool,
        crate::ai::api::call_state,
        crate::outgoing::subscriptions::list,
        crate::outgoing::subscriptions::subscribe,
        crate::outgoing::subscriptions::unsubscribe,
        crate::outgoing::subscriptions::latest,
    ),
    components(schemas(ErrorBody)),
    security(("bearer" = [])),
    modifiers(&Refusals)
)]
struct Doc;

/// Adds the bearer scheme, and the 401 and 403 every operation may answer.
struct Refusals;

impl Modify for Refusals {
    fn modify(&self, doc: &mut Document) {
        let scheme = HttpBuilder::new()
            .scheme(HttpAuthScheme::Bearer)
            .description(Some(
                "A personal or agent API key, or an OAuth access token.",
            ))
            .build();
        doc.components
            .get_or_insert_with(Default::default)
            .add_security_scheme("bearer", SecurityScheme::Http(scheme));
        let refused = |why: &str| {
            ResponseBuilder::new()
                .description(why)
                .content(
                    "application/json",
                    ContentBuilder::new()
                        .schema(Some(Ref::from_schema_name("ErrorBody")))
                        .build(),
                )
                .build()
        };
        for item in doc.paths.paths.values_mut() {
            let operations = [
                &mut item.get,
                &mut item.put,
                &mut item.post,
                &mut item.delete,
                &mut item.patch,
            ];
            for operation in operations.into_iter().flatten() {
                let answers = &mut operation.responses.responses;
                answers
                    .entry("401".into())
                    .or_insert_with(|| refused("No valid bearer token.").into());
                answers.entry("403".into()).or_insert_with(|| {
                    refused(
                        "The token may not do this: another workspace, not a member, \
                         a missing scope or permission, or an address its grant may not use.",
                    )
                    .into()
                });
            }
        }
    }
}

/// The description of `/api/v1`, as committed in `docs/api/v1.openapi.json`.
pub fn openapi_v1_json() -> String {
    let mut json = Doc::openapi()
        .to_pretty_json()
        .expect("the description serialises");
    json.push('\n');
    json
}
