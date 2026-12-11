//! Status updates of an initiative page: heading with "Post update", newest first, each with
//! its author, time and health; my own can be deleted.
//!
//! Owns: `initiative_update_section`.
//! Depends on: `app/actions/initiatives.rs`.
use super::super::*;
use crate::data::{InitiativeUpdateRow, ago, health_from_i64};
use crate::i18n;
use gpui::SharedString;

impl Tracklet {
    pub(in super::super) fn initiative_update_section(
        &mut self,
        initiative: Uuid,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let post = self
            .phdr_btn(
                "init-post-update",
                i18n::t(i18n::MAC_INITIATIVES_POST_UPDATE2),
                Some("pencil"),
                false,
                cx,
            )
            .relative()
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe("init-post-update".to_string()))
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open_initiative_update_dialog(initiative, window, cx)
            }))
            .into_any_element();
        let updates = self.initiative_updates(initiative);
        let cards: Vec<AnyElement> = updates
            .iter()
            .map(|u| self.initiative_update_card(u, cx))
            .collect();
        Self::initiative_block()
            .child(Self::initiative_heading(
                i18n::t(i18n::MAC_INITIATIVES_UPDATES),
                Some(post),
                cx,
            ))
            .when(cards.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(t.text.small)
                        .text_color(t.colors.text_tertiary)
                        .child(i18n::t(i18n::MAC_INITIATIVES_NO_UPDATES)),
                )
            })
            .child(div().flex().flex_col().gap(px(8.)).children(cards))
            .into_any_element()
    }

    fn initiative_update_card(
        &mut self,
        u: &InitiativeUpdateRow,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let uid = u.id;
        let name = self.lookup.user_name(u.author);
        let mine = u.author == self.me;
        let group: SharedString = format!("init-update-{uid}").into();
        let delete = format!("init-update-delete-{uid}");
        div()
            .id(group.clone())
            .group(group.clone())
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .rounded(t.radii.lg)
            .border_1()
            .border_color(t.colors.border_subtle)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(avatar(&name, false, 20.))
                    .child(
                        div()
                            .text_size(t.text.small)
                            .font_weight(FontWeight(500.))
                            .text_color(t.colors.text)
                            .child(name),
                    )
                    .child(
                        div()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child(ago(u.at)),
                    )
                    .child(health_pill(health_from_i64(u.health), cx))
                    .child(div().flex_1())
                    .children(mine.then(|| {
                        div()
                            .id(SharedString::from(delete.clone()))
                            .pressable(i18n::t(i18n::MAC_INITIATIVES_DELETE_UPDATE))
                            .relative()
                            .when(ui::probes_enabled(), |d| d.child(ui::probe(delete)))
                            .size(px(24.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .cursor_pointer()
                            .opacity(0.)
                            .group_hover(group.clone(), |s| s.opacity(1.))
                            .hover_bg(t.colors.row_hover, t.radii.pill)
                            .tooltip_with_shortcut(
                                i18n::t(i18n::MAC_INITIATIVES_DELETE_UPDATE),
                                None,
                            )
                            .child(icon("trash-2", 14., t.colors.text_tertiary))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.delete_initiative_update(uid, cx)
                            }))
                    })),
            )
            .child(
                div()
                    .text_size(t.text.body)
                    .line_height(px(20.))
                    .text_color(t.colors.text_secondary)
                    .child(u.body.clone()),
            )
            .into_any_element()
    }
}
