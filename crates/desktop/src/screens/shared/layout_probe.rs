//! Layout QA probes: name a scroll/column container and its child blocks so a test can assert that
//! siblings never overlap and no child sticks out of its container (`tests/layout_tests.rs`).
//!
//! Owns: `lq_container`, `lq_block`, `lq_audit`. Probes only exist under `--capture` / tests
//! (`ui::probes_enabled`), so the normal app builds no extra elements.
//! Not allowed: any visual output.
use gpui::IntoElement;
#[cfg(test)]
use gpui::{App, Bounds, Pixels};
#[cfg(test)]
use std::collections::BTreeMap;

const PREFIX: &str = "lq";

/// Probe for the parent element as the visible box of container `name`.
pub(crate) fn lq_container(name: &'static str) -> Option<impl IntoElement> {
    ui::probes_enabled().then(|| ui::probe(format!("{PREFIX}|{name}|")))
}

/// Probe for the parent element as a block (text row, card, chip row) of container `container`.
pub(crate) fn lq_block(
    container: &'static str,
    block: impl std::fmt::Display,
) -> Option<impl IntoElement> {
    ui::probes_enabled().then(|| ui::probe(format!("{PREFIX}|{container}|{block}")))
}

#[cfg(test)]
type Group = (Option<Bounds<Pixels>>, Vec<(String, Bounds<Pixels>)>);

/// A defect found by [`lq_audit`].
#[cfg(test)]
#[derive(Debug, PartialEq)]
pub(crate) struct LayoutDefect {
    pub container: String,
    pub what: String,
}

#[cfg(test)]
/// Check every probed container: no two blocks overlap by more than `tol` px in both axes, and no
/// block leaves the container's visible width. Zero-size blocks are ignored.
pub(crate) fn lq_audit(cx: &App, tol: f32) -> Vec<LayoutDefect> {
    let mut by: BTreeMap<String, Group> = BTreeMap::new();
    for (key, b) in ui::all_bounds(cx) {
        let mut parts = key.splitn(3, '|');
        if parts.next() != Some(PREFIX) {
            continue;
        }
        let (Some(c), Some(name)) = (parts.next(), parts.next()) else {
            continue;
        };
        let e = by.entry(c.to_string()).or_default();
        if name.is_empty() {
            e.0 = Some(b);
        } else {
            e.1.push((name.to_string(), b));
        }
    }
    overlaps(by, tol)
}

#[cfg(test)]
fn overlaps(by: BTreeMap<String, Group>, tol: f32) -> Vec<LayoutDefect> {
    let f = |p: Pixels| f32::from(p);
    let mut out = vec![];
    for (c, (cont, blocks)) in by {
        let blocks: Vec<_> = blocks
            .into_iter()
            .filter(|(_, b)| f(b.size.width) > 0.5 && f(b.size.height) > 0.5)
            .collect();
        if let Some(cb) = cont {
            for (n, b) in &blocks {
                if f(b.right()) > f(cb.right()) + tol || f(b.left()) < f(cb.left()) - tol {
                    out.push(LayoutDefect {
                        container: c.clone(),
                        what: format!(
                            "block '{n}' x {:.0}..{:.0} leaves container {:.0}..{:.0}",
                            f(b.left()),
                            f(b.right()),
                            f(cb.left()),
                            f(cb.right())
                        ),
                    });
                }
            }
        }
        for (i, (na, a)) in blocks.iter().enumerate() {
            for (nb, b) in &blocks[i + 1..] {
                let w = f(a.right().min(b.right())) - f(a.left().max(b.left()));
                let h = f(a.bottom().min(b.bottom())) - f(a.top().max(b.top()));
                if w > tol && h > tol {
                    out.push(LayoutDefect {
                        container: c.clone(),
                        what: format!("blocks '{na}' and '{nb}' overlap by {w:.0}x{h:.0}"),
                    });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px, size};

    fn b(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
    }

    #[test]
    fn detects_overlap_overflow_and_ignores_touching_blocks() {
        let mut m = BTreeMap::new();
        m.insert(
            "c".to_string(),
            (
                Some(b(0., 0., 100., 100.)),
                vec![
                    ("a".to_string(), b(0., 0., 100., 20.)),
                    ("touch".to_string(), b(0., 20., 100., 20.)),
                    ("over".to_string(), b(0., 38., 120., 10.)),
                ],
            ),
        );
        let d = overlaps(m, 1.);
        assert_eq!(d.len(), 2, "{d:?}");
        assert!(d[0].what.contains("leaves container"));
        assert!(d[1].what.contains("'touch' and 'over' overlap"));
    }
}
