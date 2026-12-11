//! The side panel of a document: comment threads on its passages, and the kept versions.
//! Owns: `render_document_panel`.
//! Depends on: `app/actions/document_comments.rs`.
use super::*;
use crate::app::DocPanel;
use crate::i18n;

const PANEL_W: f32 = 300.;

impl Tracklet {
    pub(super) fn render_document_panel(&mut self, id: Uuid, cx: &mut Context<Self>) -> AnyElement {
        let Some(page) = &self.doc else {
            return div().into_any_element();
        };
        let (tab, scroll) = (page.panel, page.panel_scroll.clone());
        let tabs = [
            (DocPanel::Comments, i18n::t(i18n::MAC_DOCUMENTS_COMMENTS)),
            (DocPanel::History, i18n::t(i18n::MAC_DOCUMENTS_HISTORY)),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (which, label))| {
            tab_button(("doc-tab", i), label.to_string(), tab == which, cx)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if let Some(d) = &mut this.doc {
                        d.panel = which;
                    }
                    cx.notify();
                }))
                .into_any_element()
        })
        .collect::<Vec<_>>();
        let body = match tab {
            DocPanel::Comments => self.render_document_threads(id, cx),
            DocPanel::History => self.render_document_history(id, cx),
        };
        div()
            .w(px(PANEL_W))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .child(ui::view_bar().child(ui::tab_row(cx).children(tabs)))
            .child(
                div()
                    .id("doc-panel")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .p(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .children(body)
                    .with_scrollbar_for(&scroll),
            )
            .into_any_element()
    }

    fn render_document_threads(&mut self, id: Uuid, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = theme(cx);
        let threads = self.sync.read(|c| document_threads(&c.pool, id));
        let Some(page) = &self.doc else {
            return vec![];
        };
        let (input, quote, reply_to) = (page.comment.clone(), page.quote.clone(), page.reply_to);
        let show_resolved = page.show_resolved;
        let resolved = threads
            .iter()
            .filter(|x| x.root.resolved_at.is_some())
            .count();
        let link = |key: (&'static str, usize), label: String, cx: &mut Context<Self>| {
            div()
                .id(key)
                .pressable(label.clone())
                .cursor_pointer()
                .text_size(theme(cx).text.small)
                .text_color(theme(cx).colors.text_tertiary)
                .hover(|d| d.text_color(theme(cx).colors.text))
                .child(label)
        };
        let quoted = |text: &str| {
            div()
                .pl(px(8.))
                .border_l_2()
                .border_color(t.colors.accent)
                .text_size(t.text.small)
                .text_color(t.colors.text_secondary)
                .line_clamp(3)
                .child(text.to_string())
        };
        let said = |c: &DocumentComment| {
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(t.text.small)
                        .font_weight(FontWeight(500.))
                        .child(avatar(&self.lookup.user_name(c.author_id), false, 16.))
                        .child(self.lookup.user_name(c.author_id))
                        .child(
                            div()
                                .font_weight(FontWeight(400.))
                                .text_color(t.colors.text_tertiary)
                                .child(ago(c.created_at)),
                        ),
                )
                .child(div().text_size(t.text.body).child(c.body.clone()))
        };
        let mut cards: Vec<(usize, Vec<AnyElement>, Uuid, bool, String, i64)> = vec![];
        for (i, thread) in threads.iter().enumerate() {
            let done = thread.root.resolved_at.is_some();
            if done && !show_resolved {
                continue;
            }
            let mut parts = vec![said(&thread.root).into_any_element()];
            parts.extend(
                thread
                    .replies
                    .iter()
                    .map(|r| said(r).pl(px(12.)).into_any_element()),
            );
            cards.push((
                i,
                parts,
                thread.root.id,
                done,
                thread.root.quote.clone(),
                thread.root.offset,
            ));
        }
        let mut out: Vec<AnyElement> = vec![];
        if cards.is_empty() {
            out.push(
                div()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .child(i18n::t(i18n::MAC_DOCUMENTS_SELECT_HINT))
                    .into_any_element(),
            );
        }
        for (i, parts, root, done, quote_text, offset) in cards {
            let mut card = div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .p(px(10.))
                .rounded(t.radii.lg)
                .border_1()
                .border_color(t.colors.border_subtle);
            if !quote_text.is_empty() {
                let words = quote_text.clone();
                card = card.child(
                    div()
                        .id(("doc-quote", i))
                        .pressable(i18n::fill(
                            i18n::t(i18n::MAC_DOCUMENTS_SHOW_PASSAGE),
                            "text",
                            &quote_text,
                        ))
                        .cursor_pointer()
                        .rounded(t.radii.md)
                        .hover_bg(t.colors.row_hover, t.radii.md)
                        .child(quoted(&quote_text))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.show_passage(&words, offset, window, cx)
                        })),
                );
            }
            let reply = link(
                ("doc-reply", i),
                i18n::t(i18n::MAC_DOCUMENTS_REPLY).into(),
                cx,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.reply_to_thread(root, window, cx)
            }));
            let word = if done {
                i18n::t(i18n::MAC_DOCUMENTS_REOPEN)
            } else {
                i18n::t(i18n::MAC_DOCUMENTS_RESOLVE)
            };
            let resolve =
                link(("doc-resolve", i), word.into(), cx).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| this.resolve_thread(root, !done, cx),
                ));
            out.push(
                card.children(parts)
                    .child(div().flex().gap(px(12.)).child(reply).child(resolve))
                    .into_any_element(),
            );
        }
        if resolved > 0 {
            let label = if show_resolved {
                i18n::t(i18n::MAC_DOCUMENTS_HIDE_RESOLVED).to_string()
            } else {
                i18n::fill(i18n::t(i18n::MAC_DOCUMENTS_SHOW_RESOLVED), "n", resolved)
            };
            out.push(
                link(("doc-resolved", 0), label, cx)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        if let Some(d) = &mut this.doc {
                            d.show_resolved = !d.show_resolved;
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }
        let about = match (&quote, reply_to) {
            (Some((q, _)), _) => Some(quoted(q).into_any_element()),
            (None, Some(_)) => Some(
                div()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .child(i18n::t(i18n::MAC_DOCUMENTS_REPLYING))
                    .into_any_element(),
            ),
            _ => None,
        };
        out.push(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .p(px(10.))
                .rounded(t.radii.lg)
                .bg(t.colors.control)
                .children(about)
                .child(div().text_size(t.text.body).child(input))
                .into_any_element(),
        );
        out
    }

    fn render_document_history(&mut self, id: Uuid, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = theme(cx);
        let versions = self.sync.read(|c| document_versions(&c.pool, id));
        let looking = self.doc.as_ref().and_then(|d| d.preview);
        if versions.is_empty() {
            let none = i18n::t(i18n::MAC_DOCUMENTS_VERSIONS_KEPT);
            return vec![
                div()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .child(none)
                    .into_any_element(),
            ];
        }
        versions
            .into_iter()
            .enumerate()
            .map(|(i, v)| {
                let who = self.lookup.user_name(v.author);
                let line = format!("{who} · {}", ago(v.at));
                let vid = v.id;
                div()
                    .id(("doc-version-row", i))
                    .pressable_selected(
                        i18n::fill(i18n::t(i18n::MAC_DOCUMENTS_VERSION_LINE), "line", &line),
                        looking == Some(vid),
                    )
                    .h(px(32.))
                    .flex_none()
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(t.radii.md)
                    .cursor_pointer()
                    .text_size(t.text.small)
                    .when(looking == Some(vid), |d| d.bg(t.colors.row_selected))
                    .hover_bg(t.colors.row_hover, t.radii.md)
                    .child(avatar(&who, false, 16.))
                    .child(line)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if let Some(d) = &mut this.doc {
                            d.preview = Some(vid);
                        }
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect()
    }
}
