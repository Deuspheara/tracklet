//! The place of one comment in a scrolling activity feed, and the scroll that brings it into view.
//!
//! Owns: `comment_anchor`, `REVEAL_TOP`.
//! Entry points: the comment cards of the issue detail and of the inbox preview, as a child of
//! the card. Depends on: `app::CommentScroll` (set by the opener, `app/actions/open.rs`).
//! Not allowed: deciding which comment to show.
use super::*;
use crate::app::CommentScroll;
use gpui::{ScrollHandle, SharedString, canvas};

/// Gap left above a revealed comment.
const REVEAL_TOP: f32 = 24.;

/// Invisible children of comment `id`'s card: its bounds (`comment-{id}`) and, while the card is
/// the one asked for, the scroll of `scroll` that puts it near the top. The scroll settles over a
/// few frames (content above may still be laying out), then leaves the user's scrolling alone.
pub(crate) fn comment_anchor(
    id: Uuid,
    target: Option<&CommentScroll>,
    scroll: &ScrollHandle,
) -> Vec<AnyElement> {
    let key: SharedString = format!("comment-{id}").into();
    let mut out = vec![trigger_bounds(key).into_any_element()];
    if let Some(t) = target.filter(|t| t.comment == id && t.pending()) {
        let (t, scroll) = (t.clone(), scroll.clone());
        let reveal = canvas(
            move |card, window, _cx| {
                if !t.pending() {
                    return;
                }
                // The feed is prepainted before its children: bounds and limits are current.
                let view = scroll.bounds();
                let max = scroll.max_offset().y;
                let mut offset = scroll.offset();
                let wanted = (offset.y + view.top() + px(REVEAL_TOP) - card.top())
                    .min(px(0.))
                    .max(-max);
                if (wanted - offset.y).abs() < px(1.) {
                    t.finish();
                    return;
                }
                offset.y = wanted;
                scroll.set_offset(offset);
                t.step();
                window.request_animation_frame();
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        out.push(reveal.into_any_element());
    }
    out
}
