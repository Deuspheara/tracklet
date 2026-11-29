//! What the server makes of a text: markdown and lines, one into the other (templates, series
//! and drafts keep markdown, the editor works with lines), and diagrams laid out as the desktop
//! draws them.
//!
//! Owns: the `/api/web/text` routes.
use super::common::ErrorBody;
use super::rich::{self, Line};
use super::session::WebAuth;
use crate::{error::*, state::AppState};
use axum::Json;
use model::flowchart::{Flowchart, Shape};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

/// Longest text converted, in bytes.
const TEXT_MAX: usize = 100_000;

#[derive(Serialize, Deserialize, ToSchema)]
pub struct Markdown {
    pub markdown: String,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct Lines {
    pub lines: Vec<Line>,
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(to_lines))
        .routes(routes!(to_markdown))
        .routes(routes!(diagram))
}

/// A markdown text as lines.
#[utoipa::path(post, path = "/text/lines", operation_id = "markdownToLines",
    request_body = Markdown,
    responses((status = 200, body = Lines), (status = 400, body = ErrorBody), (status = 401, body = ErrorBody)))]
async fn to_lines(_signed_in: WebAuth, Json(b): Json<Markdown>) -> ApiResult<Json<Lines>> {
    if b.markdown.len() > TEXT_MAX {
        return Err(ApiError::bad("the text is too long"));
    }
    Ok(Json(Lines {
        lines: rich::from_markdown(&b.markdown),
    }))
}

/// Lines as a markdown text.
#[utoipa::path(post, path = "/text/markdown", operation_id = "linesToMarkdown",
    request_body = Lines,
    responses((status = 200, body = Markdown), (status = 400, body = ErrorBody), (status = 401, body = ErrorBody)))]
async fn to_markdown(_signed_in: WebAuth, Json(b): Json<Lines>) -> ApiResult<Json<Markdown>> {
    let markdown = rich::to_markdown(&b.lines)?;
    if markdown.len() > TEXT_MAX {
        return Err(ApiError::bad("the text is too long"));
    }
    Ok(Json(Markdown { markdown }))
}

/// The width of a character in the box labels, in the drawing's units.
const CHAR_WIDTH: f32 = 7.5;

#[derive(Deserialize, ToSchema)]
pub struct DiagramSource {
    /// A Mermaid flowchart.
    pub source: String,
}

#[derive(Serialize, ToSchema)]
pub struct DiagramBox {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub label: String,
    /// "box", "round" or "choice".
    pub shape: &'static str,
}

#[derive(Serialize, ToSchema)]
pub struct DiagramLine {
    /// Corners, each segment horizontal or vertical.
    pub points: Vec<[f32; 2]>,
    pub label: String,
    pub arrow: bool,
}

#[derive(Serialize, ToSchema)]
pub struct Diagram {
    pub width: f32,
    pub height: f32,
    pub boxes: Vec<DiagramBox>,
    pub lines: Vec<DiagramLine>,
}

/// Lay out a flowchart.
#[utoipa::path(post, path = "/text/diagram", operation_id = "layoutDiagram",
    request_body = DiagramSource,
    responses((status = 200, body = Diagram), (status = 400, body = ErrorBody), (status = 401, body = ErrorBody)))]
async fn diagram(_signed_in: WebAuth, Json(b): Json<DiagramSource>) -> ApiResult<Json<Diagram>> {
    if b.source.len() > TEXT_MAX {
        return Err(ApiError::bad("the diagram is too long"));
    }
    let placed = Flowchart::parse(&b.source)
        .map_err(ApiError::bad)?
        .layout(CHAR_WIDTH);
    Ok(Json(Diagram {
        width: placed.width,
        height: placed.height,
        boxes: placed
            .nodes
            .into_iter()
            .map(|n| DiagramBox {
                x: n.x,
                y: n.y,
                w: n.w,
                h: n.h,
                label: n.label,
                shape: match n.shape {
                    Shape::Box => "box",
                    Shape::Round => "round",
                    Shape::Choice => "choice",
                },
            })
            .collect(),
        lines: placed
            .edges
            .into_iter()
            .map(|e| DiagramLine {
                points: e.points.into_iter().map(|(x, y)| [x, y]).collect(),
                label: e.label,
                arrow: e.arrow,
            })
            .collect(),
    }))
}
