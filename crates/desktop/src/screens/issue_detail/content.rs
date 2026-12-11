//! Scrolling content column of the issue detail: title, description, attachments, sub-issues, activity.
//!
//! Owns: `ContentParts`, `Tracklet::render_issue_content`.
//! Entry points: `render_issue_content`.
//! Depends on: `sub_issues`, `activity`, `reactions`.
use super::*;
use crate::i18n;
use crate::screens::shared::layout_probe::{lq_block, lq_container};
use gpui::Div;

use ui::TextInput;

/// Pre-rendered pieces assembled into the content column.
pub(crate) struct ContentParts {
    pub id: Uuid,
    pub title: gpui::Entity<TextInput>,
    pub desc: gpui::Entity<TextInput>,
    pub scroll: gpui::ScrollHandle,
    pub attachments: Option<AnyElement>,
    /// Chips of the reactions to the issue.
    pub reactions: Vec<AnyElement>,
    pub sub_issues: Div,
    pub relations: Div,
    pub git_links: Div,
    /// The documents written for this issue.
    pub documents: Option<AnyElement>,
    pub activity_head: Div,
    pub activity_list: Div,
    pub composer: Div,
    /// Offer to format a description stored as plain markdown.
    pub format: Option<AnyElement>,
    /// Cards of the description's links (`shared::link_previews`).
    pub desc_previews: Option<AnyElement>,
}

/// From this window width the issue's text stands 48 px off the edges.
const ROOMY_WIN: f32 = 1100.;

impl Tracklet {
    /// Scrollable column (max width `CONTENT_MAX`) holding the issue body.
    pub(crate) fn render_issue_content(
        &self,
        p: ContentParts,
        cx: &mut Context<Self>,
    ) -> ui::Overlaid {
        let t = theme(cx);
        let ContentParts {
            id,
            title,
            desc,
            desc_previews,
            scroll,
            attachments: attachment_el,
            reactions,
            sub_issues,
            relations,
            git_links,
            documents,
            activity_head,
            activity_list,
            composer,
            format,
        } = p;
        div()
            .id("detail-scroll")
            .children(lq_container("issue-content"))
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .track_scroll(&scroll)
            // The page keeps well off the edges where it has the room.
            .px(px(if self.nav.win_w >= ROOMY_WIN {
                48.
            } else {
                24.
            }))
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .w_full()
                    .max_w(px(metrics::CONTENT_MAX))
                    .pt(px(63.))
                    .pb(px(44.))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .children(lq_block("issue-content", "title"))
                            .font_family(ui::FONT_DISPLAY)
                            .text_size(px(22.7))
                            .line_height(px(28.))
                            .font_weight(FontWeight(600.))
                            .text_color(t.colors.text)
                            .child(title),
                    )
                    .children(format)
                    // Description: rich text editor (marks, blocks, mentions, remote carets).
                    .child(
                        div()
                            .id("description")
                            .children(lq_block("issue-content", "description"))
                            .mt(px(27.))
                            .text_size(px(14.8))
                            .line_height(px(24.))
                            .text_color(t.colors.text_secondary)
                            .child(desc)
                            .children(desc_previews),
                    )
                    .children(attachment_el)
                    .child(
                        div()
                            .mt(px(26.))
                            .min_h(px(24.))
                            .px(px(6.))
                            .flex()
                            .items_start()
                            .gap(px(4.))
                            .child(
                                div()
                                    .min_w_0()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(6.))
                                    .children(reactions)
                                    .child(self.add_reaction_button(
                                        ISSUE_REACTION_ANCHOR,
                                        None,
                                        cx,
                                    )),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .child(
                                        icon_btn("attach", "paperclip", cx)
                                            .on_click(cx.listener(move |this, _, _w, cx| {
                                                this.pick_files(id, cx)
                                            }))
                                            .tooltip_with_shortcut(
                                                i18n::t(i18n::MAC_ISSUES_ATTACH_FILE),
                                                None,
                                            ),
                                    )
                                    .child(
                                        icon_btn("add-relation-row", "link", cx)
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.open_picker(
                                                    PickerKind::RelationType,
                                                    window,
                                                    cx,
                                                )
                                            }))
                                            .tooltip_with_shortcut(
                                                i18n::t(i18n::MAC_ISSUES_ADD_RELATION),
                                                crate::keymap::shortcut_in(
                                                    "IssueDetail",
                                                    "issue::AddRelation",
                                                ),
                                            ),
                                    )
                                    .child(
                                        icon_btn("add-document", "file-text", cx)
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                let home = crate::app::DocHome {
                                                    issue: Some(id),
                                                    ..Default::default()
                                                };
                                                this.create_document(home, None, window, cx)
                                            }))
                                            .tooltip_with_shortcut(
                                                i18n::t(i18n::MAC_ISSUES_NEW_DOCUMENT),
                                                None,
                                            ),
                                    ),
                            ),
                    )
                    .child(relations)
                    .child(git_links)
                    .child(sub_issues)
                    .children(documents.map(|d| div().mt(px(16.)).px(px(6.)).child(d)))
                    .child(activity_head)
                    .child(activity_list)
                    .child(div().mt(px(12.)).child(composer)),
            )
            .with_scrollbar_for(&scroll)
    }
}
