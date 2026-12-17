//! One document: its title, where it belongs, and its text (or the kept version being looked
//! at); what can be done with it stands in the location bar.
//! Owns: `render_document`, `render_document_lead`, `render_document_actions`.
//! Depends on: `panel`, `app/actions/documents.rs`.
use super::*;
use crate::i18n;

/// Widest a document's text runs.
const MEASURE: f32 = 720.;

impl Tracklet {
    pub(crate) fn render_document(&mut self, id: Uuid, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let found = self.documents(|d| d.id == id).into_iter().next();
        let (Some(doc), Some(page)) = (found, self.doc.as_ref().filter(|p| p.id == id)) else {
            return empty_block(
                Art::Issues,
                i18n::t(i18n::MAC_DOCUMENTS_NOT_AVAILABLE),
                Some(i18n::t(i18n::MAC_DOCUMENTS_ARCHIVED_HINT).into()),
                vec![],
                false,
                cx,
            );
        };
        let (title, body, preview) = (page.title.clone(), page.body.clone(), page.preview);
        let scroll = page.scroll.clone();
        let action = |key: &'static str, label: &'static str, cx: &mut Context<Self>| {
            button(key, label, BtnKind::Secondary, false, cx)
        };
        // Where it belongs; what can be done with it stands in the location bar.
        let place = div()
            .text_size(t.text.small)
            .text_color(t.colors.text_tertiary)
            .child(self.document_place(&doc));
        let text: AnyElement = match preview.and_then(|v| {
            self.sync.read(|c| {
                document_versions(&c.pool, id)
                    .into_iter()
                    .find(|x| x.id == v)
            })
        }) {
            Some(version) => {
                let vid = version.id;
                let layout = crate::data::shown(&version.content);
                let about = i18n::fill(
                    &i18n::fill(
                        &i18n::fill(
                            i18n::t(i18n::MAC_DOCUMENTS_VERSION_BY),
                            "title",
                            if version.title.is_empty() {
                                i18n::t(i18n::MAC_DOCUMENTS_UNTITLED)
                            } else {
                                &version.title
                            },
                        ),
                        "name",
                        self.lookup.user_name(version.author),
                    ),
                    "when",
                    ago(version.at),
                );
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.))
                            .p(px(8.))
                            .rounded(t.radii.md)
                            .bg(t.colors.group_header)
                            .text_size(t.text.small)
                            .child(div().flex_1().min_w_0().child(about))
                            .child(
                                action(
                                    "doc-restore",
                                    i18n::t(i18n::MAC_DOCUMENTS_RESTORE_THIS_VERSION),
                                    cx,
                                )
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _, cx| {
                                        this.restore_version(vid, cx)
                                    },
                                )),
                            )
                            .child(
                                action(
                                    "doc-preview-close",
                                    i18n::t(i18n::MAC_DOCUMENTS_BACK_TO_NOW),
                                    cx,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _, cx| {
                                        if let Some(d) = &mut this.doc {
                                            d.preview = None;
                                        }
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                    .child(ui::input::rich_read(&layout, "doc-version", 10, cx))
                    .into_any_element()
            }
            None => div().min_h(px(320.)).child(body).into_any_element(),
        };
        let column = div()
            .w_full()
            .max_w(px(MEASURE))
            .px(px(24.))
            .pt(px(28.))
            .pb(px(80.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(place)
            .child(
                div()
                    .font_family(ui::FONT_DISPLAY)
                    .text_size(px(22.))
                    .line_height(px(30.))
                    .font_weight(FontWeight(600.))
                    .text_color(t.colors.text)
                    .child(title),
            )
            .child(text);
        let main = div()
            .id("doc-scroll")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .flex()
            .flex_col()
            .items_center()
            .child(column)
            .with_scrollbar_for(&scroll);
        div()
            .id("document")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .child(main)
            .child(self.render_document_panel(id, cx))
            .children(shared::popover::leaving(
                self,
                cx,
                "doc-menu",
                |t| t.doc.as_ref().is_some_and(|d| d.menu),
                |t, v| {
                    if let Some(d) = &mut t.doc {
                        d.menu = v;
                    }
                },
                |t, cx| t.render_document_menu(id, doc.template, cx),
            ))
            .into_any_element()
    }

    /// Beside the document's name in the location bar: the menu of what is done to it now and
    /// then.
    pub(crate) fn render_document_lead(
        &mut self,
        id: Uuid,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if self.doc.as_ref().is_none_or(|p| p.id != id) {
            return vec![];
        }
        vec![
            ui::icon_btn("doc-more", "ellipsis", cx)
                .tooltip_with_shortcut(i18n::t(i18n::MAC_DOCUMENTS_DOCUMENT_ACTIONS), None)
                .child(ui::trigger_bounds("doc-more"))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    if let Some(d) = &mut this.doc {
                        d.menu = !d.menu;
                    }
                    cx.notify();
                }))
                .into_any_element(),
        ]
    }

    /// At the right end of the location bar: comment on what is selected, and follow.
    pub(crate) fn render_document_actions(
        &mut self,
        id: Uuid,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if self.doc.as_ref().is_none_or(|p| p.id != id) {
            return vec![];
        }
        let following = self.is_following(id);
        vec![
            ui::bare_button("doc-comment", "message-circle", false, cx)
                .tooltip_with_shortcut(i18n::t(i18n::MAC_DOCUMENTS_COMMENT_ON_SELECTION), None)
                .child(ui::trigger_bounds("doc-comment"))
                .on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.quote_selection(window, cx)
                    }),
                )
                .into_any_element(),
            ui::bare_button(
                "doc-follow",
                if following { "bell-filled" } else { "bell" },
                following,
                cx,
            )
            .tooltip_with_shortcut(
                if following {
                    i18n::t(i18n::MAC_DOCUMENTS_FOLLOWING)
                } else {
                    i18n::t(i18n::MAC_DOCUMENTS_FOLLOW)
                },
                None,
            )
            .child(ui::trigger_bounds("doc-follow"))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_following(id, cx)))
            .into_any_element(),
        ]
    }

    fn render_document_menu(
        &mut self,
        id: Uuid,
        template: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.doc.as_ref().is_some_and(|d| d.menu) {
            return None;
        }
        let anchor = shared::popover::trigger(cx, "doc-more")?;
        let close = |this: &mut Self| {
            if let Some(d) = &mut this.doc {
                d.menu = false;
            }
        };
        let item = |key: &'static str, label: &'static str, cx: &mut Context<Self>| {
            menu_row(key, false, cx)
                .relative()
                .child(ui::trigger_bounds(key))
                .child(label)
        };
        let template_label = if template {
            i18n::t(i18n::MAC_DOCUMENTS_STOP_USING_AS_TEMPLATE)
        } else {
            i18n::t(i18n::MAC_DOCUMENTS_USE_AS_TEMPLATE)
        };
        let flip = item("doc-template-toggle", template_label, cx);
        let flip_act = shared::popover::dismiss_with(cx, move |this, _, cx| {
            close(this);
            this.set_document_template(id, !template, cx);
            cx.notify();
        });
        let archive = item("doc-archive", i18n::t(i18n::MAC_DOCUMENTS_ARCHIVE), cx);
        let archive_act = shared::popover::dismiss_with(cx, move |this, window, cx| {
            close(this);
            this.archive_document(id, window, cx);
            cx.notify();
        });
        Some(
            ui::nav_menu(
                "doc-menu",
                i18n::t(i18n::MAC_DOCUMENTS_DOCUMENT_ACTIONS),
                anchor,
                popover_shell(220., cx),
            )
            .item(ui::NavItem::new(flip, flip_act).label(template_label))
            .item(
                ui::NavItem::new(archive, archive_act).label(i18n::t(i18n::MAC_DOCUMENTS_ARCHIVE)),
            )
            .page("doc-more".to_string())
            .on_close(shared::popover::dismiss_with(cx, move |this, _, cx| {
                close(this);
                cx.notify();
            }))
            .into_any_element(),
        )
    }
}
