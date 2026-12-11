//! Buttons of the inbox preview header and chip row: issue menu, favourite, subscribe, copy, and
//! "write a comment" (which opens the issue with the composer focused).
//! Owns: `render_preview_issue_buttons`, `render_preview_subscribe_button`,
//! `render_preview_copy_buttons`, `open_preview_composer`.
//! Entry points: called from `render_inbox_preview`.
use super::*;
use crate::i18n;

impl Tracklet {
    /// Issue actions menu and favourite star.
    pub(super) fn render_preview_issue_buttons(
        &self,
        issue: Uuid,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let t = theme(cx);
        let starred = self.nav.favorites.contains(FavKind::Issue, issue);
        let more = icon_btn("pv-more", "ellipsis", cx)
            .size(px(20.))
            .ml(px(-3.))
            .tooltip_with_shortcut(i18n::t(i18n::MAC_LISTS_ISSUE_ACTIONS), None)
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe("pv-more".to_string()))
            })
            .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                this.open_context_menu(issue, e.position(), window, cx)
            }));
        let star = div()
            .id("pv-star")
            .pressable_toggled(i18n::t(i18n::MAC_LISTS_FAVORITE), starred)
            .size(px(20.))
            .ml(px(1.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .hover_bg(t.colors.row_hover, t.radii.pill)
            .tooltip_with_shortcut(
                if starred {
                    i18n::t(i18n::MAC_LISTS_REMOVE_FROM_FAVORITES)
                } else {
                    i18n::t(i18n::MAC_LISTS_ADD_TO_FAVORITES)
                },
                None,
            )
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe("pv-star".to_string()))
            })
            .child(icon(
                "star",
                14.,
                if starred {
                    t.colors.warn
                } else {
                    t.colors.text_secondary
                },
            ))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.toggle_favorite(FavKind::Issue, issue, cx)
            }));
        vec![more.into_any_element(), star.into_any_element()]
    }

    /// Bell: subscribe to or unsubscribe from the issue.
    pub(super) fn render_preview_subscribe_button(
        &self,
        issue: Uuid,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let on = self.is_subscribed(issue);
        icon_btn("pv-mute", if on { "bell-off" } else { "bell" }, cx)
            .size(px(28.))
            .tooltip_with_shortcut(
                if on {
                    i18n::t(i18n::MAC_LISTS_UNSUBSCRIBE_FROM_NOTIFICATIONS)
                } else {
                    i18n::t(i18n::MAC_LISTS_SUBSCRIBE_TO_NOTIFICATIONS)
                },
                None,
            )
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe("pv-mute".to_string()))
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.toggle_subscription(&[issue], cx)
            }))
            .into_any_element()
    }

    /// Copy link, identifier and git branch name.
    pub(super) fn render_preview_copy_buttons(
        &self,
        issue: Uuid,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        [
            (
                "pv-link",
                "link",
                i18n::t(i18n::MAC_LISTS_COPY_LINK),
                CopyField::Url,
            ),
            (
                "pv-copy",
                "copy",
                i18n::t(i18n::MAC_LISTS_COPY_ISSUE_ID),
                CopyField::Id,
            ),
            (
                "pv-branch",
                "git-branch",
                i18n::t(i18n::MAC_LISTS_COPY_GIT_BRANCH_NAME),
                CopyField::Branch,
            ),
        ]
        .into_iter()
        .map(|(id, glyph, tip, what)| {
            icon_btn(id, glyph, cx)
                .size(px(29.))
                .tooltip_with_shortcut(tip, None)
                .when(ui::probes_enabled(), |d| d.child(ui::probe(id.to_string())))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.copy_issue_field(issue, what, cx)
                }))
                .into_any_element()
        })
        .collect()
    }

    /// Open the previewed issue ready to write a comment.
    pub(super) fn open_preview_composer(
        &mut self,
        issue: Uuid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.run_cmd(PaletteCmd::Open(issue), window, cx);
        if let Some(d) = &self.detail {
            focus_input(&d.comment, window, cx);
        }
    }
}
