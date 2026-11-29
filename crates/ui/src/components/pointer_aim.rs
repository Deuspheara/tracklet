//! Pointer safety for a submenu: a pointer crossing sibling rows on its way into the submenu must
//! not switch it. The classic triangle: from where the pointer was to the two corners of the
//! submenu's near edge.
//! Entry points: `heading_to` (pure). The caller keeps the last pointer position and takes the
//! crossed row after `motion::AIM_REST` if the pointer stays on it. Draws nothing.
use gpui::{Bounds, Pixels, Point};

/// Slack above and below the submenu, so its corners are not a knife edge.
const SLACK: f32 = 8.;

/// Whether the move `from` -> `to` aims into `target` (beside `from`, left or right of it).
pub fn heading_to(from: Point<Pixels>, to: Point<Pixels>, target: Bounds<Pixels>) -> bool {
    let (fx, fy) = (f32::from(from.x), f32::from(from.y));
    let (tx, ty) = (f32::from(to.x), f32::from(to.y));
    let (left, right) = (f32::from(target.left()), f32::from(target.right()));
    let edge = if left >= fx { left } else { right };
    // How far of the way to the near edge this move went.
    let t = (tx - fx) / (edge - fx);
    if !(t > 0. && t <= 1.) {
        return false;
    }
    let top = fy + t * (f32::from(target.top()) - SLACK - fy);
    let bottom = fy + t * (f32::from(target.bottom()) + SLACK - fy);
    ty >= top && ty <= bottom
}

#[cfg(test)]
mod tests {
    use super::heading_to;
    use gpui::{Bounds, point, px, size};

    fn menu(x: f32) -> Bounds<gpui::Pixels> {
        Bounds {
            origin: point(px(x), px(100.)),
            size: size(px(200.), px(240.)),
        }
    }

    #[test]
    fn a_diagonal_into_the_submenu_aims_at_it() {
        let from = point(px(100.), px(120.));
        assert!(heading_to(from, point(px(120.), px(140.)), menu(240.)));
        assert!(heading_to(from, point(px(180.), px(200.)), menu(240.)));
        // The same, with the submenu flipped to the left.
        let from = point(px(500.), px(120.));
        assert!(heading_to(from, point(px(470.), px(150.)), menu(200.)));
    }

    #[test]
    fn moving_down_or_away_does_not() {
        let from = point(px(100.), px(120.));
        assert!(!heading_to(from, point(px(100.), px(160.)), menu(240.)));
        assert!(!heading_to(from, point(px(102.), px(170.)), menu(240.)));
        assert!(!heading_to(from, point(px(80.), px(140.)), menu(240.)));
        assert!(!heading_to(from, from, menu(240.)));
    }
}
