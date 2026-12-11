//! The dependency lines of the timeline: from a blocker's bar end to the start of the bar it
//! blocks, in red when the dates break the dependency.
//! Owns: `Bar`, `dependency_lines`.
//! Depends on: `crate::data::dep_violated`.
use super::*;
use crate::i18n;
use std::collections::HashMap;

/// Where a drawn bar sits and the dates it shows (dragged ones while dragging).
pub(super) struct Bar {
    pub y: f32,
    pub x0: f32,
    pub x1: f32,
    pub start: i64,
    pub end: i64,
}

/// Run of a line away from a bar before it turns.
const STUB: f32 = 8.;
/// Where a line that has to come back runs: in the gap above, or under, the blocked bar.
const ABOVE: f32 = 15.;
const BELOW: f32 = 14.;

/// The corners of the line from a blocker's end `(ax, ay)` to a blocked start `(bx, by)`.
fn path(ax: f32, ay: f32, bx: f32, by: f32) -> Vec<(f32, f32)> {
    let out = ax + STUB;
    if bx - STUB >= out {
        return vec![(ax, ay), (out, ay), (out, by), (bx, by)];
    }
    let lane = if by > ay { by - ABOVE } else { by + BELOW };
    let back = bx - STUB;
    vec![
        (ax, ay),
        (out, ay),
        (out, lane),
        (back, lane),
        (back, by),
        (bx, by),
    ]
}

/// Every dependency whose two projects both have a bar.
pub(super) fn dependency_lines(
    rows: &[PRow],
    bars: &HashMap<Uuid, Bar>,
    cx: &gpui::App,
) -> Vec<AnyElement> {
    let t = theme(cx);
    let mut out = vec![];
    let mut n = 0usize;
    for blocked in rows {
        let Some(to) = bars.get(&blocked.id) else {
            continue;
        };
        for blocker in rows.iter().filter(|r| blocked.blockers.contains(&r.id)) {
            let Some(from) = bars.get(&blocker.id) else {
                continue;
            };
            let broken = dep_violated(blocker.state, Some(from.end), Some(to.start));
            let color = if broken {
                t.colors.danger
            } else {
                t.colors.text_quaternary
            };
            for pair in path(from.x1, from.y, to.x0, to.y).windows(2) {
                let ((ax, ay), (bx, by)) = (pair[0], pair[1]);
                out.push(
                    div()
                        .absolute()
                        .left(px(ax.min(bx)))
                        .top(px(ay.min(by)))
                        .w(px((bx - ax).abs().max(1.)))
                        .h(px((by - ay).abs().max(1.)))
                        .bg(color)
                        .into_any_element(),
                );
            }
            let about = i18n::fill(
                &i18n::fill(
                    i18n::t(i18n::MAC_PROJECTS_A_BLOCKS_B),
                    "blocker",
                    &blocker.name,
                ),
                "blocked",
                &blocked.name,
            );
            let end = div()
                .id(("tl-dep", n))
                .role(gpui::Role::Label)
                .aria_label(if broken {
                    i18n::fill(i18n::t(i18n::MAC_PROJECTS_STARTS_TOO_EARLY), "text", &about)
                } else {
                    about
                });
            out.push(
                ui::observed(end)
                    .absolute()
                    .left(px(to.x0 - 5.))
                    .top(px(to.y - 2.))
                    .size(px(5.))
                    .rounded_full()
                    .bg(color)
                    .into_any_element(),
            );
            n += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_goes_back_only_when_the_blocked_bar_starts_too_far_left() {
        assert_eq!(path(100., 10., 140., 80.).len(), 4);
        let back = path(100., 10., 60., 80.);
        assert_eq!(back.len(), 6);
        assert_eq!((back[0], back[5]), ((100., 10.), (60., 80.)));
        assert!(
            back.windows(2)
                .all(|p| p[0].0 == p[1].0 || p[0].1 == p[1].1)
        );
    }
}
