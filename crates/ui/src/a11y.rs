//! What controls tell assistive technology, for tests: role, name and states, read from the
//! elements' own accessibility nodes as they were last painted. A control built on the foundation
//! reports itself; another element does with `.test_support()` (`TestSupportExt`).
//!
//! Owns: `controls`, `named`, re-exports. Test builds only (feature `test-support`).
pub use gpui::Role;
use gpui::Window;
pub use gpui_base::TestSupportExt;
pub use gpui_base::test_support::{ElementSnapshot, snapshots};

/// Every painted, visible control that has a role, top to bottom, then left to right.
pub fn controls(window: &Window) -> Vec<ElementSnapshot> {
    let mut found: Vec<_> = snapshots(window)
        .into_iter()
        .filter(|s| s.visible() && s.role().is_some())
        .collect();
    found.sort_by_key(|s| {
        let at = s.bounds().origin;
        (f32::from(at.y) as i64, f32::from(at.x) as i64)
    });
    found
}

/// The one visible control whose accessible name is `name`.
pub fn named(window: &Window, name: &str) -> ElementSnapshot {
    let mut found: Vec<_> = controls(window)
        .into_iter()
        .filter(|s| s.label() == Some(name))
        .collect();
    assert_eq!(found.len(), 1, "controls named {name:?}");
    found.remove(0)
}
