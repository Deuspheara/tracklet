//! The sub-initiatives of an initiative page: heading with "Add sub-initiatives" and one row
//! per initiative directly under it (status, progress).
//!
//! Owns: `initiative_sub_section`.
//! States of a row: rest, hover.
//! Depends on: `app/actions/initiatives.rs` (progress).
use super::super::*;
use crate::data::initiative_status;
use crate::i18n;
use gpui::SharedString;

impl Tracklet {
    pub(in super::super) fn initiative_sub_section(
        &mut self,
        initiative: Uuid,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut subs = self.initiative_rows();
        subs.retain(|r| r.parent == Some(initiative));
        let add = self
            .phdr_btn(
                "init-add-subs",
                i18n::t(i18n::MAC_INITIATIVES_ADD_SUB_INITIATIVES),
                Some("plus"),
                false,
                cx,
            )
            .relative()
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe("init-add-subs".to_string()))
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.toggle_initiative_menu(InitMenu::Subs(initiative), cx)
            }))
            .into_any_element();
        let rows: Vec<AnyElement> = subs
            .iter()
            .map(|r| self.initiative_sub_row(r, cx))
            .collect();
        Self::initiative_block()
            .child(Self::initiative_heading(
                i18n::t(i18n::MAC_INITIATIVES_SUB_INITIATIVES),
                Some(add),
                cx,
            ))
            .children(rows)
            .into_any_element()
    }

    fn initiative_sub_row(&mut self, r: &InitiativeRow, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let id = r.id;
        let scope = self.initiative_scope(id);
        let (status, kind) = initiative_status(r.status);
        let key = format!("init-sub-row-{id}");
        div()
            .id(SharedString::from(key.clone()))
            .pressable(r.name.clone())
            .relative()
            .when(ui::probes_enabled(), |d| d.child(ui::probe(key)))
            .h(px(36.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(12.))
            .rounded(t.radii.md)
            .cursor_pointer()
            .hover_bg(t.colors.row_hover, t.radii.md)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open_initiative(id, window, cx)
            }))
            .child(self.initiative_glyph(r.color, 14.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(t.text.body)
                    .text_color(t.colors.text)
                    .child(r.name.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(6.))
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .child(status_icon(kind, t.status_color(kind), 14.))
                    .child(status),
            )
            .child(
                div()
                    .w(px(88.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.))
                    .child(progress_bar(
                        "initiative-sub-progress",
                        scope.frac(),
                        40.,
                        4.,
                        cx,
                    ))
                    .child(
                        div()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_secondary)
                            .child(format!("{}%", scope.percent())),
                    ),
            )
            .into_any_element()
    }
}
