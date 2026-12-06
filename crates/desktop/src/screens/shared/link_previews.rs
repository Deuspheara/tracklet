//! The cards of a text's links to Figma, Loom, YouTube, Vimeo and Miro (TRK-234), under an issue's
//! description and under each comment, as on the web (`features/link-previews`): thumbnail, title,
//! provider · author, opening the link. A link without a preview shows no card: it stays as the
//! plain link in the text.
//!
//! Owns: `Tracklet::render_link_previews`.
//! Depends on: `model::link_preview` (which links), `services::link_previews` (what the server says).
use super::*;
use crate::services::link_previews::{LinkPreview, Shown, link_previews};
use gpui::{ElementId, ObjectFit, SharedString, StyledImage, img};
use model::richtext::RichLayout;

const CARD_H: f32 = 56.;
const CARD_MAX_W: f32 = 480.;
const THUMB_W: f32 = 96.;

/// The icon of a preview's kind.
fn kind_icon(kind: &str) -> &'static str {
    match kind {
        "video" => "camera",
        "board" => "layout-grid",
        _ => "pencil",
    }
}

impl Tracklet {
    /// The cards of `layout`'s links (asked of the server as they are first drawn); `None` when
    /// none has a card yet. `key` tells the cards of one text from another's.
    pub(crate) fn render_link_previews(
        &self,
        key: &str,
        layout: &RichLayout,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let links = model::link_preview::preview_links(layout);
        if links.is_empty() {
            return None;
        }
        self.ensure_link_previews(&links, cx);
        let workspace = crate::api_client::ApiClient::from_sync(&self.sync).workspace;
        let t = theme(cx);
        let cards: Vec<AnyElement> = link_previews(cx, workspace, &links)
            .into_iter()
            .enumerate()
            .filter_map(|(i, (url, shown))| match shown {
                Shown::Card(p, thumb) => Some(card(key, i, url, p, thumb, &t)),
                Shown::Asking | Shown::Plain => None,
            })
            .collect();
        (!cards.is_empty()).then(|| {
            div()
                .mt(px(8.))
                .flex()
                .flex_col()
                .gap(px(6.))
                .children(cards)
                .into_any_element()
        })
    }
}

fn card(
    key: &str,
    i: usize,
    url: String,
    p: LinkPreview,
    thumb: Option<std::sync::Arc<gpui::Image>>,
    t: &Theme,
) -> AnyElement {
    let title: SharedString = p.title.clone().unwrap_or_else(|| url.clone()).into();
    let meta: SharedString = match &p.author {
        Some(author) => format!("{} · {author}", p.provider_name),
        None => p.provider_name.clone(),
    }
    .into();
    let icon = kind_icon(&p.kind);
    let lead = match thumb {
        Some(image) => div()
            .h_full()
            .w(px(THUMB_W))
            .flex_none()
            .border_r_1()
            .border_color(t.colors.border_subtle)
            .child(img(image).size_full().object_fit(ObjectFit::Cover)),
        None => div()
            .h_full()
            .w(px(CARD_H))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .border_r_1()
            .border_color(t.colors.border_subtle)
            .child(ui::icon(icon, 16., t.colors.text_tertiary)),
    };
    div()
        .id(ElementId::NamedInteger(
            format!("{key}-preview").into(),
            i as u64,
        ))
        .pressable(format!("{title}, {meta}"))
        .h(px(CARD_H))
        .max_w(px(CARD_MAX_W))
        .flex()
        .items_center()
        .gap(px(12.))
        .pr(px(12.))
        .overflow_hidden()
        .rounded(t.radii.lg)
        .border_1()
        .border_color(t.colors.border_subtle)
        .bg(t.colors.raised)
        .cursor_pointer()
        .hover_bg(t.colors.row_hover, t.radii.lg)
        .focusable()
        .focus_visible(|d| d.bg(t.colors.row_hover))
        .tooltip_with_shortcut(SharedString::from(url.clone()), None)
        .on_click(move |_, _, cx| cx.open_url(&url))
        .when(ui::probes_enabled(), |d| {
            d.child(ui::probe(format!("{key}-preview-{i}")))
        })
        .child(lead)
        .child(
            div()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .truncate()
                        .text_size(px(14.))
                        .font_weight(FontWeight(500.))
                        .text_color(t.colors.text)
                        .child(title),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .text_size(t.text.small)
                        .text_color(t.colors.text_tertiary)
                        .child(ui::icon(icon, 11., t.colors.text_tertiary))
                        .child(div().truncate().child(meta)),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_has_an_icon_and_others_fall_back() {
        assert_eq!(kind_icon("video"), "camera");
        assert_eq!(kind_icon("board"), "layout-grid");
        assert_eq!(kind_icon("design"), "pencil");
        assert_eq!(kind_icon("other"), "pencil");
    }
}
