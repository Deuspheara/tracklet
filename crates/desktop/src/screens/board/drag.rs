//! Board drag state: which card is dragged, the slot it would drop into, and scrolling while it is
//! held near an edge.
//!
//! Owns: the `BoardDrag` gpui global, `DragView`, the drop-slot tracker and edge auto-scroll.
//! Entry points: `start`, `snapshot`, `track_column`, `auto_scroll`.
//! Depends on: `columns::ColKey`, `props`; card bounds recorded under `card_key`.
use super::columns::ColKey;
use super::props::{EDGE_SPEED, EDGE_ZONE};
use super::*;
use gpui::{Axis, Bounds, Pixels, Point, ScrollHandle, canvas, point};

/// Where a card would go: a column and an index among its other cards.
pub(super) type Slot = (ColKey, usize);

/// Bounds key of the card of `issue` (drop positions are judged against it).
pub(super) fn card_key(issue: Uuid) -> String {
    format!("bcard:{issue}")
}

/// Transient drag state shared by the columns and cards (valid only while a drag is active).
#[derive(Default)]
pub(super) struct BoardDrag {
    pub dragging: Option<Uuid>,
    /// Where the card was picked up.
    pub origin: Option<Slot>,
    /// Slot under the pointer, if it is over a column.
    pub over: Option<Slot>,
    /// Height of the dragged card (the placeholder keeps it).
    pub height: Pixels,
    /// Pointer position at pick-up, and its offset inside the card.
    pub start: Point<Pixels>,
    pub grab: Point<Pixels>,
    /// Slot drawn last frame and the one before it (the placeholder slides between them).
    shown: Option<Slot>,
    previous: Option<Slot>,
    generation: u64,
}
impl gpui::Global for BoardDrag {}

/// What one frame draws of the drag.
#[derive(Clone, Copy)]
pub(super) struct DragView {
    pub issue: Uuid,
    pub height: Pixels,
    /// Where the placeholder is.
    pub slot: Option<Slot>,
    /// Where it just left (a gap closing there).
    pub previous: Option<Slot>,
    /// The column under the pointer.
    pub over: Option<ColKey>,
    /// Changes with every slot change (animation identity); 0 before the first.
    pub generation: u64,
}

/// Begin a drag of `issue` picked up at `start` from `origin`.
pub(super) fn start(issue: Uuid, origin: Option<Slot>, at: Point<Pixels>, cx: &mut App) {
    let card = ui::bounds_of(cx, &card_key(issue)).unwrap_or(Bounds {
        origin: at,
        ..Default::default()
    });
    let generation = cx.default_global::<BoardDrag>().generation;
    *cx.default_global::<BoardDrag>() = BoardDrag {
        dragging: Some(issue),
        origin,
        height: card.size.height,
        start: at,
        grab: at - card.origin,
        generation,
        ..Default::default()
    };
}

/// The drag to draw this frame, if a card is being dragged.
pub(super) fn snapshot(cx: &mut App) -> Option<DragView> {
    if !cx.has_active_drag() {
        return None;
    }
    let g = cx.default_global::<BoardDrag>();
    let issue = g.dragging?;
    let slot = g.over.or(g.origin);
    if g.shown != slot {
        g.previous = g.shown;
        if g.shown.is_some() {
            g.generation += 1;
        }
        g.shown = slot;
    }
    Some(DragView {
        issue,
        height: g.height,
        slot,
        previous: g.previous,
        over: g.over.map(|o| o.0),
        generation: g.generation,
    })
}

/// Index among `ids` (a column's cards without the dragged one) for a pointer at height `y`:
/// after every card whose middle is above it.
pub(super) fn index_at(middles: impl Iterator<Item = Option<f32>>, y: f32) -> usize {
    middles.take_while(|m| m.is_none_or(|m| m < y)).count()
}

/// Cards left out of the last frame, true if above the visible part of their column. Their
/// recorded bounds are old, so the side they are on stands for their place.
#[derive(Default)]
struct Culled(std::collections::HashMap<Uuid, bool>);
impl gpui::Global for Culled {}

/// Say whether `issue`'s card was drawn (`None`) or left out above or below.
pub(super) fn set_culled(issue: Uuid, above: Option<bool>, cx: &mut App) {
    let culled = &mut cx.default_global::<Culled>().0;
    match above {
        Some(above) => culled.insert(issue, above),
        None => culled.remove(&issue),
    };
}

fn slot_index(ids: &[Uuid], dragged: Uuid, y: Pixels, cx: &App) -> usize {
    let culled = cx.try_global::<Culled>();
    let middles =
        ids.iter()
            .filter(|i| **i != dragged)
            .map(|i| match culled.and_then(|c| c.0.get(i)) {
                Some(true) => Some(f32::MIN),
                Some(false) => Some(f32::MAX),
                None => ui::bounds_of(cx, &card_key(*i)).map(|b| f32::from(b.center().y)),
            });
    index_at(middles, f32::from(y))
}

/// Update the slot while the pointer (at `at`) moves relative to column `col` occupying `area`;
/// true when it changed.
pub(super) fn track_column(
    col: ColKey,
    ids: &[Uuid],
    area: Bounds<Pixels>,
    at: Point<Pixels>,
    cx: &mut App,
) -> bool {
    let Some(dragged) = cx.default_global::<BoardDrag>().dragging else {
        return false;
    };
    let next = area
        .contains(&at)
        .then(|| (col, slot_index(ids, dragged, at.y, cx)));
    let g = cx.default_global::<BoardDrag>();
    let mine = g.over.is_some_and(|o| o.0 == col);
    if (next.is_none() && !mine) || next == g.over {
        return false;
    }
    g.over = next;
    true
}

/// Scroll step in px per frame for a pointer at `pos` inside `lo..hi`: negative near `lo`,
/// positive near `hi`, growing linearly to `EDGE_SPEED` at the edge itself.
pub(super) fn edge_velocity(pos: f32, lo: f32, hi: f32) -> f32 {
    if pos < lo || pos > hi {
        0.
    } else if pos < lo + EDGE_ZONE {
        -EDGE_SPEED * (lo + EDGE_ZONE - pos) / EDGE_ZONE
    } else if pos > hi - EDGE_ZONE {
        EDGE_SPEED * (pos - (hi - EDGE_ZONE)) / EDGE_ZONE
    } else {
        0.
    }
}

/// Invisible child of the board that pans `handle` while a card is held near an edge along `axis`.
/// It asks for the next frame itself, so the pointer may rest. `columns` (the children of the
/// scrolled element, for the horizontal pan) keeps the drop slot under the resting pointer.
pub(super) fn auto_scroll(
    handle: ScrollHandle,
    axis: Axis,
    columns: Vec<(ColKey, Vec<Uuid>)>,
) -> impl IntoElement {
    canvas(
        move |_, window, cx| {
            if !cx.has_active_drag() {
                return;
            }
            let area = handle.bounds();
            let p = window.mouse_position();
            if !area.contains(&p) {
                return;
            }
            let (offset, max) = (handle.offset(), handle.max_offset());
            let step = |pos: Pixels, lo: Pixels, hi: Pixels, off: Pixels, max: Pixels| {
                let v = edge_velocity(f32::from(pos), f32::from(lo), f32::from(hi));
                (off - px(v)).clamp(-max, px(0.))
            };
            let next = match axis {
                Axis::Horizontal => point(
                    step(p.x, area.left(), area.right(), offset.x, max.x),
                    offset.y,
                ),
                Axis::Vertical => point(
                    offset.x,
                    step(p.y, area.top(), area.bottom(), offset.y, max.y),
                ),
            };
            if next == offset {
                return;
            }
            handle.set_offset(next);
            let under = columns.iter().enumerate().find(|(i, _)| {
                handle.bounds_for_item(*i).is_some_and(|b| {
                    let x = p.x - next.x;
                    x >= b.left() && x < b.right()
                })
            });
            if let Some((_, (col, ids))) = under
                && let Some(dragged) = cx.default_global::<BoardDrag>().dragging
            {
                let at = slot_index(ids, dragged, p.y, cx);
                cx.default_global::<BoardDrag>().over = Some((*col, at));
            }
            window.request_animation_frame();
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_0()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edge_velocity_ramps_only_near_the_edges() {
        assert_eq!(edge_velocity(500., 0., 1000.), 0.);
        assert_eq!(edge_velocity(0., 0., 1000.), -EDGE_SPEED);
        assert_eq!(edge_velocity(1000., 0., 1000.), EDGE_SPEED);
        assert_eq!(
            edge_velocity(1000. - EDGE_ZONE / 2., 0., 1000.),
            EDGE_SPEED / 2.
        );
        assert_eq!(edge_velocity(-5., 0., 1000.), 0.);
    }

    #[test]
    fn index_counts_the_cards_above_the_pointer() {
        let mids = || [Some(10.), Some(30.), Some(50.)].into_iter();
        assert_eq!(index_at(mids(), 0.), 0);
        assert_eq!(index_at(mids(), 11.), 1);
        assert_eq!(index_at(mids(), 49.), 2);
        assert_eq!(index_at(mids(), 900.), 3);
    }
}
