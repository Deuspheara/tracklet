//! Disclosure caret of a section or folder: a chevron that turns when it opens.
//! Props: id (unique per caret), open, size, colour.
//! States: closed (points right), open (points down); turns over `fast`, instant when motion is
//! reduced.
//! Entry points: `disclosure_caret`, `sidebar_caret` (the small filled triangle).
use super::icon::icon;
use crate::motion;
use gpui::prelude::*;
use gpui::{ElementId, Hsla, Transformation, percentage};

/// A chevron pointing right when closed and down when open.
pub fn disclosure_caret(
    id: impl Into<ElementId>,
    open: bool,
    size: f32,
    color: Hsla,
) -> impl IntoElement {
    motion::tween(id, if open { 1. } else { 0. }, motion::FAST, move |v| {
        icon("chevron-right", size, color)
            .with_transformation(Transformation::rotate(percentage(0.25 * v)))
    })
}

/// The filled sidebar caret: points down when open and turns to point right when closed.
pub fn sidebar_caret(
    id: impl Into<ElementId>,
    open: bool,
    size: f32,
    color: Hsla,
) -> impl IntoElement {
    motion::tween(id, if open { 1. } else { 0. }, motion::FAST, move |v| {
        // A quarter turn back from rest, written as a share of a full turn (0..=1).
        let turn = (0.75 + 0.25 * v).clamp(0., 1.);
        icon("caret-down-filled", size, color)
            .with_transformation(Transformation::rotate(percentage(turn)))
    })
}
