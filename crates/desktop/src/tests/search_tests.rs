//! The search page finds issues by what their comments say, and opens them there.
//!
//! Depends on: `tests` (offline fixture).
use super::boot;
use crate::data::View;
use crate::screens::Hit;
use gpui::TestAppContext;
use model::*;
use sync_client::{LocalStore as _, PersistBatch};
use uuid::Uuid;

#[gpui::test]
fn a_comment_match_is_listed_once_per_issue_and_opens_at_the_comment(cx: &mut TestAppContext) {
    let (fx, view, vcx) = boot(cx);
    let (issue, titled) = (fx.issues[1], fx.issues[2]);
    let comment = |id: u128, issue: Uuid, words: &str| {
        let id = Uuid::from_u128(id);
        let mut f = Fields::new();
        f.insert("id".into(), Value::Id(id));
        f.insert("issue_id".into(), Value::Id(issue));
        f.insert("body".into(), Value::Bytes(richtext::from_plain(words)));
        Row::new(ModelKind::Comment, id, f)
    };
    let rows = [
        comment(7001, issue, "the handshake never completes"),
        comment(7002, issue, "handshake again"),
    ];
    let mut batch = PersistBatch::default();
    for row in rows {
        batch.rows.insert((row.model, row.id), Some(row.clone()));
        fx.sync.with_core(|c| c.pool.set(row));
    }
    view.update(vcx, |t, _| t.store.apply(batch).unwrap());
    view.update_in(vcx, |t, window, cx| t.open_search(window, cx));
    vcx.run_until_parked();
    vcx.simulate_input("handshake");
    vcx.run_until_parked();
    let hits = view.read_with(vcx, |t, _| t.search.hits.clone());
    let [Hit::Comment(found, comment)] = hits[..] else {
        panic!("one comment hit: {hits:?}")
    };
    assert_eq!(found, issue);
    assert!(titled != found);
    view.read_with(vcx, |t, _| {
        assert!(t.search.snippets[&comment].contains("handshake"))
    });
    vcx.simulate_keystrokes("enter");
    vcx.run_until_parked();
    view.read_with(vcx, |t, _| {
        assert!(t.view != View::Search);
        assert_eq!(t.detail.as_ref().map(|d| d.id), Some(issue));
        assert!(t.nav.links.reveal.is_some_and(|r| r.issue == issue));
    });
}
