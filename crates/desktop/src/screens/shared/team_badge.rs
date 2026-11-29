//! The mark of a team: its icon, or its initial, in its colour on nothing.
//!
//! Owns: `team_badge`.
use crate::data::TeamInfo;
use gpui::{AnyElement, App, FontWeight, IntoElement, ParentElement, Styled, div, px};
use ui::{Mode, avatar_color, icon, theme};

/// The badge of `team`, `size` px square.
pub(crate) fn team_badge(team: &TeamInfo, size: f32, cx: &App) -> AnyElement {
    let t = theme(cx);
    let square = div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center();
    if !team.icon.is_empty() {
        let color = team.color.unwrap_or(t.colors.text_secondary);
        return square
            .child(icon(&team.icon, size - 2., color))
            .into_any_element();
    }
    // The disc colours were chosen to carry white ink; as ink themselves they are pushed away
    // from the surface they stand on.
    let mut ink = team.color.unwrap_or_else(|| avatar_color(&team.name));
    ink.l = match t.mode {
        Mode::Dark => ink.l.max(0.68),
        Mode::Light => ink.l.min(0.40),
    };
    square
        .text_size(px((size * 0.7).max(11.)))
        .font_weight(FontWeight(500.))
        .text_color(ink)
        .child(team.name.chars().next().unwrap_or('T').to_string())
        .into_any_element()
}
