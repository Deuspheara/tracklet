//! Issue detail pane: orchestrates the content column, composer and properties rail (its bar is
//! the location bar, `top_bar`).
//!
//! Owns: `Tracklet::render_issue_detail` and the `TOP_H` metric.
//! Entry points: `render_issue_detail` (called from `root_view`).
//! Depends on: `state` (data), `activity`, `git_links`, `sub_issues`, `top_bar`, `properties_panel`, `composer`,
//! `content`, `shared::reactions`, `shared::comment_anchor`.

mod activity;
mod comment_card;
mod composer;
mod content;
mod description_history;
mod git_links;
mod properties_panel;
mod property_names;
mod relations;
mod state;
mod sub_issues;
mod top_bar;

use super::*;
use crate::i18n;

use comment_card::CommentView;
use content::*;
use shared::comment_anchor::comment_anchor;
use shared::reactions::{ReactionBar, header_anchor};
use state::*;

/// Height of the row of buttons above the properties.
pub(crate) const TOP_H: f32 = metrics::BAR_H;
/// Height of the properties when they sit under the issue (phone widths).
const PHONE_RAIL_H: f32 = 220.;

impl Tracklet {
    /// The issue detail pane, or `None` when no issue is open.
    pub(crate) fn render_issue_detail(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.refresh_remote_cursors(cx);
        let d = self.detail.as_ref()?;
        let unformatted = d.unformatted;
        let t = theme(cx);
        let id = d.id;
        let l = self.lookup.clone();
        let l_for_rel = l.clone();
        let (title, desc, comment, scroll) = (
            d.title.clone(),
            d.desc.clone(),
            d.comment.clone(),
            d.scroll.clone(),
        );
        self.register_files(id, cx);
        let IssueData {
            issue,
            acts,
            subs,
            attachments,
            reactions,
            first_at,
            links,
            branches,
        } = self.collect_issue_data(id, &l, &t, cx);
        let issue = issue?;
        let desc_previews = match issue.get("description") {
            Some(Value::Bytes(b)) => {
                self.render_link_previews("description", &crate::data::shown(b), cx)
            }
            _ => None,
        };
        let attachment_el = self.attachment_section(id, &attachments, cx);
        let bar = ReactionBar {
            issue: id,
            comment: None,
            groups: &reactions,
        };
        let chips = self.render_reaction_bar(bar, &l, cx);
        let f = self.issue_facts(id, issue, l);
        let props_panel = self.render_properties_panel(&f, cx);
        let sub_issues = self.render_sub_issues(id, subs, cx);
        let rel_rows = self.collect_relation_rows(id, &l_for_rel, &t);
        let relations = self.render_relations(rel_rows, cx);
        let git_links = self.render_git_links(links, branches, cx);
        let (activity_head, activity_list) = self.render_activity(&f, acts, &first_at, cx);
        let reply_to = self.reply_target_name();
        let composer = self.render_comment_composer(comment, reply_to, cx);
        let format = unformatted.then(|| {
            div()
                .mt(px(20.))
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(t.text.small)
                .text_color(t.colors.text_tertiary)
                .child(i18n::t(i18n::MAC_ISSUES_MARKDOWN_NOTE))
                .child(
                    button(
                        "format-markdown",
                        i18n::t(i18n::MAC_ISSUES_FORMAT),
                        BtnKind::Secondary,
                        false,
                        cx,
                    )
                    .on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| this.format_description(cx)),
                    ),
                )
                .into_any_element()
        });
        let home = crate::app::DocHome {
            issue: Some(id),
            ..Default::default()
        };
        // Only once there is one: the row of buttons above starts the first.
        let documents = (!self.documents(|d| d.issue == Some(id)).is_empty())
            .then(|| self.render_document_resources("issue-docs", home, cx));
        let content = self.render_issue_content(
            ContentParts {
                id,
                title,
                desc,
                desc_previews,
                scroll,
                attachments: attachment_el,
                reactions: chips,
                sub_issues,
                relations,
                git_links,
                documents,
                activity_head,
                activity_list,
                composer,
                format,
            },
            cx,
        );

        let phone = self.nav.phone();
        let root = div()
            .id("detail")
            .key_context("IssueDetail")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .when(phone, |d| d.flex_col())
            .bg(t.colors.canvas)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .when(!phone, |d| d.h_full())
                    .flex()
                    .flex_col()
                    .child(content),
            )
            .when(!self.nav.phone_short(), |d| d.child(props_panel))
            .children(self.render_reaction_picker(cx));
        // Files dropped anywhere on the detail (or its editors) become attachments.
        Some(self.attach_drop_target(root, id, cx).into_any_element())
    }
}
