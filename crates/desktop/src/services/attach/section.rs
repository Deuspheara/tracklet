//! Render of the attachments strip (cards + inline previews) and the drop target wrapper.
//!
//! Owns: `Tracklet::attachment_section`, `Tracklet::attach_drop_target`.
//! Not allowed: network calls (see `upload`, `cache`).
use super::state::*;
use crate::app::Tracklet;
use crate::i18n;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, ClickEvent, Context, ExternalPaths, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use model::ModelKind;
use ui::{CardSpec, attach_card, card_btn, image_placeholder, image_preview, preview_size, theme};
use uuid::Uuid;

impl Tracklet {
    /// Hand the files of `issue` to the texts, so that a line linking to one shows its card.
    /// Call it before those texts are built.
    pub fn register_files(&mut self, issue: Uuid, cx: &mut Context<Self>) {
        let rows: Vec<AttRow> = self.sync.read(|c| {
            c.pool
                .by_index(ModelKind::Attachment, "issue_id", issue)
                .map(AttRow::from_record)
                .filter(|r| !ui::has_thumbnail(&r.content_type))
                .collect()
        });
        let app = cx.entity().downgrade();
        for row in rows {
            let app = app.clone();
            let file = ui::input::RichFile {
                name: row.name.clone().into(),
                content_type: row.content_type.clone().into(),
                size: row.size,
                open: std::rc::Rc::new({
                    let row = row.clone();
                    move |cx| {
                        let row = row.clone();
                        let _ = app.update(cx, |t, cx| t.open_attachment(row, cx));
                    }
                }),
            };
            ui::input::set_rich_file(cx, row.id, file);
        }
    }

    /// Strip cards (synced + pending uploads) and inline image previews. `None` when empty.
    pub fn attachment_section(
        &mut self,
        issue: Uuid,
        rows: &[AttRow],
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let uploads: Vec<Upload> = global(cx)
            .uploads
            .iter()
            .filter(|u| u.issue == issue)
            .cloned()
            .collect();
        if rows.is_empty() && uploads.is_empty() {
            return None;
        }
        let t = theme(cx);
        let mut cards: Vec<AnyElement> = vec![];
        let mut previews: Vec<AnyElement> = vec![];
        for r in rows {
            let picture = ui::has_thumbnail(&r.content_type);
            if picture {
                self.ensure_image(r, cx);
            }
            let spec = CardSpec {
                thumbnail: thumbnail(r.id, cx),
                name: r.name.clone().into(),
                content_type: r.content_type.clone().into(),
                size: r.size,
                progress: None,
                error: None,
            };
            let (rid, orow) = (r.id, r.clone());
            let mut remove = vec![];
            if self.may_delete(ModelKind::Attachment, rid) {
                remove.push(
                    card_btn(("att-rm", rid.as_u128() as u64), "trash-2", cx)
                        .accessibility_label(i18n::t(i18n::MAC_SERVICES_REMOVE_ATTACHMENT))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            cx.stop_propagation();
                            this.remove_attachment(rid, cx);
                        }))
                        .into_any_element(),
                );
            }
            cards.push(
                attach_card(("att", rid.as_u128() as u64), &spec, remove, cx)
                    .cursor_pointer()
                    .hover(|d| d.bg(t.colors.row_hover))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        this.open_attachment(orow.clone(), cx)
                    }))
                    .into_any_element(),
            );
            if picture {
                let orow = r.clone();
                let st = global(cx).images.get(&r.id).cloned();
                match st {
                    Some(ImgState::Ready(img, (w, h))) => {
                        let (pw, ph) = preview_size(w, h);
                        previews.push(
                            image_preview(("att-img", rid.as_u128() as u64), img, pw, ph, cx)
                                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                    this.open_attachment(orow.clone(), cx)
                                }))
                                .into_any_element(),
                        );
                    }
                    Some(ImgState::Loading) => previews.push(
                        image_placeholder(("att-ph", rid.as_u128() as u64), cx).into_any_element(),
                    ),
                    _ => {}
                }
            }
        }
        for u in &uploads {
            let uid = u.id;
            let spec = CardSpec {
                thumbnail: thumbnail(uid, cx),
                name: u.name.clone().into(),
                content_type: u.content_type.clone().into(),
                size: u.size,
                progress: u.error.is_none().then_some(u.progress),
                error: u.error.clone().map(Into::into),
            };
            let mut actions = vec![];
            if u.error.is_some() && u.size > 0 && (u.size as usize) <= MAX_BYTES {
                actions.push(
                    card_btn(("up-retry", uid.as_u128() as u64), "refresh-cw", cx)
                        .accessibility_label(i18n::t(i18n::MAC_SERVICES_RETRY_UPLOAD))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            this.retry_upload(uid, cx)
                        }))
                        .into_any_element(),
                );
            }
            actions.push(
                card_btn(("up-x", uid.as_u128() as u64), "x", cx)
                    .accessibility_label(i18n::t(i18n::MAC_SERVICES_CANCEL_UPLOAD))
                    .on_click(
                        cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            this.dismiss_upload(uid, cx)
                        }),
                    )
                    .into_any_element(),
            );
            cards.push(
                attach_card(("up", uid.as_u128() as u64), &spec, actions, cx).into_any_element(),
            );
        }
        Some(
            div()
                .id("attachments")
                .mt(px(24.))
                .pb(px(60.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .children(cards)
                .when(!previews.is_empty(), |d| {
                    d.child(
                        div()
                            .mt(px(4.))
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .children(previews),
                    )
                })
                .into_any_element(),
        )
    }

    /// Wire drop (with a drag-over highlight) onto a container that shows the issue's attachments.
    pub fn attach_drop_target(
        &self,
        el: gpui::Stateful<gpui::Div>,
        issue: Uuid,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let t = theme(cx);
        el.drag_over::<ExternalPaths>(move |s, _, _, _| s.bg(t.colors.accent_soft))
            .on_drop(
                cx.listener(move |this, p: &ExternalPaths, _w: &mut Window, cx| {
                    this.attach_paths(issue, p.paths().to_vec(), cx);
                }),
            )
    }
}

/// The decoded picture of attachment `id`, once it is there.
fn thumbnail(id: Uuid, cx: &mut gpui::App) -> Option<std::sync::Arc<gpui::Image>> {
    match global(cx).images.get(&id) {
        Some(ImgState::Ready(picture, _)) => Some(picture.clone()),
        _ => None,
    }
}
