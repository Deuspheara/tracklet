//! The team archive: `G X` shows what was deleted and archived, and Restore brings it back.
//!
//! Depends on: `tests` (offline fixture of three Todo issues).
use super::boot;
use crate::data::{View, is_trashed};
use crate::screens::ArchiveEntry;
use gpui::{Modifiers, TestAppContext};
use model::*;
use uuid::Uuid;

#[gpui::test]
fn the_archive_lists_deleted_and_archived_issues_and_restores_them(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let team = Uuid::from_u128(2);
    let [deleted, archived, _] = fx.issues[..] else {
        panic!("three issues")
    };
    view.update(vcx, |t, cx| {
        t.delete_issues(&[deleted], cx);
        t.archive_issues(&[archived], false, cx);
    });
    vcx.simulate_keystrokes("g x");
    vcx.run_until_parked();
    view.read_with(vcx, |t, _| {
        assert!(t.view == View::Archive(team));
        let found = t.archive_entries(team);
        assert!(matches!(
            found[..],
            [
                ArchiveEntry::Heading("Recently deleted", 1),
                ArchiveEntry::Deleted(a, _),
                ArchiveEntry::Heading("Archived issues", 1),
                ArchiveEntry::Archived(b, _),
            ] if a == deleted && b == archived
        ));
    });
    // The first Restore button is the deleted issue's.
    let at = vcx.update(|window, _| {
        let restore = ui::a11y::controls(window)
            .into_iter()
            .find(|c| c.label() == Some("Restore"))
            .expect("a Restore button");
        restore.bounds().center()
    });
    vcx.simulate_click(at, Modifiers::default());
    vcx.run_until_parked();
    view.read_with(vcx, |t, _| {
        assert!(t.detail.is_none(), "the button does not open the row");
        assert_eq!(t.archive_entries(team).len(), 2);
    });
    assert!(!fx.sync.read(|c| is_trashed(&c.pool, deleted)));
    view.update(vcx, |t, cx| t.archive_issues(&[archived], true, cx));
    view.read_with(vcx, |t, _| assert!(t.archive_entries(team).is_empty()));
    let live = fx.sync.read(|c| {
        c.pool
            .all(ModelKind::Issue)
            .filter(|r| r.get("archived_at").is_some_and(Value::is_null))
            .count()
    });
    assert_eq!(live, 3);
}
