//! How a value looks: its glyph and the colour of its segment.
//!
//! Owns: `Look`. Statuses and priorities have fixed chart colours; other values take the series
//! slot `ColourSlots` hands them, "unset" is neutral and the rest fold into "Other".
//! Depends on: `ui` glyphs and `Theme::chart`.
use super::*;
use crate::data::insights::{Dimension, Key};
use std::collections::HashMap;
use ui::ChartColors;

/// Chart colours of the segments of one drawing.
pub(crate) struct Look {
    dim: Dimension,
    slots: HashMap<Key, usize>,
    colors: ChartColors,
}

impl Look {
    pub(crate) fn new(dim: Dimension, slots: HashMap<Key, usize>, cx: &gpui::App) -> Self {
        Look {
            dim,
            slots,
            colors: theme(cx).chart(),
        }
    }

    /// The colour of segment `key`; `None` when it belongs to "Other".
    pub(crate) fn color(&self, key: Key) -> Option<Hsla> {
        let c = &self.colors;
        match (self.dim, key) {
            // Backlog, todo, in progress, done, canceled.
            (Dimension::Status, Key::Num(k)) => Some(match k {
                0 => c.neutral,
                1 => c.series[2],
                2 => c.series[3],
                3 => c.series[6],
                _ => c.series[4],
            }),
            (Dimension::Priority, Key::Num(p)) => Some(match p {
                1..=4 => c.ramp[p as usize - 1],
                _ => c.neutral,
            }),
            (_, Key::Unset) => Some(c.neutral),
            _ => self.slots.get(&key).map(|s| c.series[*s]),
        }
    }

    pub(crate) fn other(&self) -> Hsla {
        self.colors.other
    }
}

impl Tracklet {
    /// The mark in front of a value: the glyph the lists use for it.
    pub(crate) fn insights_glyph(
        &self,
        dim: Dimension,
        key: Key,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let l = &self.lookup;
        let dot = |color: Hsla| {
            div()
                .size(px(8.))
                .flex_none()
                .rounded_full()
                .bg(color)
                .into_any_element()
        };
        let glyph = |name: &str| icon(name, 14., t.colors.text_tertiary).into_any_element();
        let short = |text: String| {
            div()
                .text_size(t.text.micro)
                .text_color(t.colors.text_tertiary)
                .whitespace_nowrap()
                .child(text)
                .into_any_element()
        };
        let inner = match (dim, key) {
            (Dimension::Status, Key::Num(k)) => status_icon(k, t.status_color(k), 14.),
            (Dimension::Priority, Key::Num(p)) => priority_icon(p, cx),
            (Dimension::Assignee, Key::Id(u)) => {
                let agent = l.users.get(&u).is_some_and(|x| x.is_agent);
                avatar(&l.user_name(u), agent, 16.).into_any_element()
            }
            (Dimension::Assignee, _) => glyph("circle-user-round"),
            (Dimension::Label, Key::Id(u)) => {
                dot(l.labels.get(&u).map_or(t.colors.muted, |x| x.color))
            }
            (Dimension::Project, Key::Id(u)) => dot(l
                .projects
                .iter()
                .find(|p| p.id == u)
                .map_or(t.colors.muted, |p| p.color)),
            (Dimension::Cycle, Key::Id(u)) => match l.cycles.iter().find(|c| c.id == u) {
                Some(c) => short(c.number.to_string()),
                None => glyph("refresh-cw"),
            },
            (Dimension::Team, Key::Id(u)) => match l.team(u) {
                Some(team) => short(team.key.clone()),
                None => glyph("users"),
            },
            _ => glyph("minus"),
        };
        div()
            .min_w(px(16.))
            .h(px(16.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .child(inner)
            .into_any_element()
    }
}
