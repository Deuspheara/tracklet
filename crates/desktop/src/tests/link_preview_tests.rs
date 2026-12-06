//! Link preview cards (TRK-234): a comment's allow-listed link shows a card once the server has
//! answered, and a link without a preview (or to another site) shows none.
//!
//! Depends on: `tests` (offline fixture), `services::link_previews::keep` (answers stand in for the
//! server's).
use super::boot;
use crate::services::link_previews::{LinkPreview, Shown, keep, link_previews};
use gpui::TestAppContext;
use uuid::Uuid;

#[gpui::test]
fn a_known_link_shows_a_card_and_a_plain_one_does_not(cx: &mut TestAppContext) {
    ui::force_probes();
    let (fx, view, vcx) = boot(cx);
    let issue = fx.issues[0];
    let loom = "https://www.loom.com/share/walkthrough";
    let video = "https://youtu.be/talk";
    let (ws, with_card, other) = view.update(vcx, |t, cx| {
        let ws = crate::api_client::ApiClient::from_sync(&t.sync).workspace;
        let preview = LinkPreview {
            id: Uuid::from_u128(0x11c1),
            provider: "loom".into(),
            provider_name: "Loom".into(),
            kind: "video".into(),
            title: Some("Checkout walk-through".into()),
            author: Some("Maya Chen".into()),
            has_thumbnail: false,
        };
        keep(cx, (ws, loom.into()), Shown::Card(preview, None));
        keep(cx, (ws, video.into()), Shown::Plain);
        let with_card = t.add_comment_body(
            issue,
            model::markdown::from_markdown(&format!("Flow: {loom}\n\nTalk: {video}")),
            None,
            cx,
        );
        let other = t.add_comment_body(
            issue,
            model::richtext::from_plain("See https://github.com/a/b"),
            None,
            cx,
        );
        (ws, with_card.expect("comment"), other.expect("comment"))
    });
    view.update_in(vcx, |t, window, cx| t.open_detail(issue, window, cx));
    for _ in 0..3 {
        vcx.update(|window, _| window.refresh());
        vcx.run_until_parked();
    }
    let card =
        |vcx: &mut gpui::VisualTestContext, key: String| vcx.update(|_, cx| ui::probe_of(cx, &key));
    let loom_card = card(vcx, format!("comment-{with_card}-preview-0"));
    assert!(
        loom_card.is_some_and(|b| b.size.height > gpui::px(40.)),
        "the Loom card is drawn"
    );
    assert!(
        card(vcx, format!("comment-{with_card}-preview-1")).is_none(),
        "no card for the plain link"
    );
    assert!(
        card(vcx, format!("comment-{other}-preview-0")).is_none(),
        "no card for other sites"
    );
    let shown = vcx.update(|_, cx| link_previews(cx, ws, &[video.to_string()]));
    assert!(
        matches!(shown[0].1, Shown::Plain),
        "the plain link was not asked again"
    );
}
