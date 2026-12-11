//! One comment of the activity feed: author header with hover actions, rich body, reply thread controls.
//!
//! Owns: `CommentView`, `Tracklet::render_comment_card`.
//! Entry points: `render_comment_card` (called while collecting the issue data).
//! Depends on: `state::Act`, `shared::reactions`, `shared::comment_anchor`. Replies are indented under their root; own comments can be edited
//! (inline editor) and deleted (undoable); reaction chips sit under the body.
use super::*;
use crate::i18n;
use gpui::SharedString;

/// How a comment sits in its thread and what the viewer may do with it.
pub(crate) struct CommentView {
    /// 0 for a root comment, 1 for a reply.
    pub depth: usize,
    /// Replies under this root (0 for replies).
    pub replies: usize,
    /// The root's replies are folded away.
    pub folded: bool,
    pub me: Uuid,
    /// Editor when this very comment is being edited.
    pub editor: Option<gpui::Entity<ui::TextInput>>,
    /// Reactions to this comment.
    pub reactions: Vec<crate::data::ReactionGroup>,
    /// The emoji picker hangs from this card's header button (which then stays visible).
    pub picking: bool,
}

impl Tracklet {
    /// Comment card for activity entry `n` (author, time, hover actions, rich body).
    pub(crate) fn render_comment_card(
        &self,
        n: usize,
        r: &Row,
        l: &Lookup,
        t: &Theme,
        v: CommentView,
        cx: &mut Context<Self>,
    ) -> Act {
        let cid = r.id;
        let author = r.id_field("author_id").unwrap_or_default();
        let mine = author == v.me;
        let u = l.users.get(&author);
        let name = u.map_or(i18n::t(i18n::MAC_ISSUES_SOMEONE).to_string(), |u| {
            u.name.clone()
        });
        let body = match r.get("body") {
            Some(Value::Bytes(b)) => crate::data::shown(b),
            _ => Default::default(),
        };
        // Cards of its links to Figma, Loom, YouTube, Vimeo or Miro, under the text.
        let previews = match v.editor {
            Some(_) => None,
            None => self.render_link_previews(&format!("comment-{cid}"), &body, cx),
        };
        let group: SharedString = format!("comment-{n}").into();
        let hover_btn =
            |bid: &'static str, name: &'static str, tp: &'static str, cx: &mut Context<Self>| {
                icon_btn((bid, n), name, cx)
                    .opacity(0.)
                    .group_hover(group.clone(), |s| s.opacity(1.))
                    .tooltip_with_shortcut(tp, None)
            };
        let body_el = match &v.editor {
            Some(input) => div()
                .mt(px(6.))
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .px(px(10.))
                        .py(px(8.))
                        .rounded(t.radii.md)
                        .border_1()
                        .border_color(t.colors.border_focus)
                        .bg(t.colors.canvas)
                        .text_size(px(14.))
                        .child(input.clone()),
                )
                .child(
                    div()
                        .text_size(t.text.small)
                        .text_color(t.colors.text_quaternary)
                        .child(i18n::t(i18n::MAC_ISSUES_SAVE_CANCEL_HINT)),
                )
                .into_any_element(),
            None => div()
                .mt(px(4.))
                .text_size(px(14.))
                .line_height(px(22.))
                .text_color(t.colors.text)
                .child(ui::input::rich_read(
                    &body,
                    format!("comment-body-{cid}"),
                    ui::read_order(r.int("created_at")),
                    cx,
                ))
                .children(previews)
                .into_any_element(),
        };
        let thread_toggle = (v.depth == 0 && v.replies > 0).then(|| {
            let msg = match (v.folded, v.replies == 1) {
                (true, true) => i18n::MAC_ISSUES_SHOW_REPLY,
                (true, false) => i18n::MAC_ISSUES_SHOW_REPLIES,
                (false, true) => i18n::MAC_ISSUES_HIDE_REPLY,
                (false, false) => i18n::MAC_ISSUES_HIDE_REPLIES,
            };
            let label = i18n::fill(i18n::t(msg), "n", v.replies);
            div()
                .id(("thread-toggle", n))
                .pressable(label.clone())
                .mt(px(8.))
                .h(px(24.))
                .flex()
                .items_center()
                .gap(px(6.))
                .cursor_pointer()
                .text_size(t.text.small)
                .font_weight(FontWeight(500.))
                .text_color(t.colors.text_tertiary)
                .hover(|d| d.text_color(t.colors.text))
                .child(icon(
                    if v.folded {
                        "chevron-right"
                    } else {
                        "chevron-down"
                    },
                    12.,
                    t.colors.text_quaternary,
                ))
                .child(label)
                .on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_thread(cid, cx)),
                )
        });
        let issue = r.id_field("issue_id").unwrap_or_default();
        let bar = ReactionBar {
            issue,
            comment: Some(cid),
            groups: &v.reactions,
        };
        let chips = self.render_reaction_bar(bar, l, cx);
        let chip_row = (!chips.is_empty()).then(|| {
            div()
                .mt(px(8.))
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
                .children(chips)
                .child(self.add_reaction_button(format!("react-row-{cid}"), Some(cid), cx))
        });
        let react = self
            .add_reaction_button(header_anchor(cid), Some(cid), cx)
            .when(!v.picking, |d| {
                d.opacity(0.).group_hover(group.clone(), |s| s.opacity(1.))
            });
        // Where this card is, and the scroll to it when a notification or link asks.
        let anchor = self.detail.as_ref().map_or_else(Vec::new, |d| {
            comment_anchor(cid, self.nav.links.scroll.as_ref(), &d.scroll)
        });
        Act {
            at: r.int("created_at"),
            ev: None,
            el: Some(
                div()
                    .group(group.clone())
                    .when(v.depth == 0, |d| d.mx(px(-9.)).p(px(16.)))
                    .when(v.depth > 0, |d| {
                        d.ml(px(23.))
                            .mr(px(-9.))
                            .px(px(14.))
                            .py(px(12.))
                            .border_l_2()
                            .border_color(t.colors.border_strong)
                    })
                    .flex()
                    .flex_col()
                    .rounded(t.radii.lg)
                    .bg(t.colors.raised)
                    .border_1()
                    .border_color(t.colors.border_subtle)
                    .children(anchor)
                    .child(
                        div()
                            .h(px(24.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(avatar(&name, u.is_some_and(|u| u.is_agent), 20.))
                            .child(
                                div()
                                    .text_size(t.text.body)
                                    .font_weight(FontWeight(500.))
                                    .text_color(t.colors.text)
                                    .child(name),
                            )
                            .when(u.is_some_and(|u| u.is_agent), |d| {
                                d.child(badge("agent", cx))
                            })
                            .child(
                                div()
                                    .text_size(t.text.small)
                                    .text_color(t.colors.text_tertiary)
                                    .child(ago(r.int("created_at"))),
                            )
                            .child(div().flex_1())
                            .child(
                                hover_btn(
                                    "link-comment",
                                    "link",
                                    i18n::t(i18n::MAC_ISSUES_COPY_LINK),
                                    cx,
                                )
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _, cx| {
                                        this.copy_comment_link(cid, cx)
                                    },
                                )),
                            )
                            .child(
                                hover_btn("reply", "reply", i18n::t(i18n::MAC_ISSUES_REPLY), cx)
                                    .on_click(cx.listener(
                                        move |this, _: &ClickEvent, window, cx| {
                                            this.start_reply(cid, window, cx)
                                        },
                                    )),
                            )
                            .when(mine, |d| {
                                d.child(
                                    hover_btn(
                                        "edit-comment",
                                        "pencil",
                                        i18n::t(i18n::MAC_ISSUES_EDIT),
                                        cx,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _: &ClickEvent, window, cx| {
                                            this.start_comment_edit(cid, window, cx)
                                        },
                                    )),
                                )
                                .child(
                                    hover_btn(
                                        "delete-comment",
                                        "trash-2",
                                        i18n::t(i18n::MAC_ISSUES_DELETE_COMMENT),
                                        cx,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _: &ClickEvent, window, cx| {
                                            this.delete_comment(cid, cx);
                                            // The button leaves with the card: keep ⌘Z live.
                                            window.focus(&this.focus, cx);
                                        },
                                    )),
                                )
                            })
                            .child(react),
                    )
                    .child(body_el)
                    .children(chip_row)
                    .children(thread_toggle)
                    .into_any_element(),
            ),
        }
    }
}
