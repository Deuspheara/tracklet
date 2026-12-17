//! The left sidebar: workspace header, inbox, my issues, agent, workspace pages, favorites, saved
//! views, team folders and "Invite people".
//!
//! Owns: `render_sidebar`.
//! Entry points: `Tracklet::render_sidebar` (called by the root view).
//! Depends on: `nav_item` (rows, section folding), `active`, `footer`, `settings` (invite dialog).
use super::SIDE_X;
use super::nav_item::fold_rows;
use super::*;
use crate::i18n;

impl Tracklet {
    /// The whole sidebar column.
    pub(crate) fn render_sidebar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let unread = self.unread_count();
        let spot = self.active_spot();
        let teams = self.lookup.teams.clone();
        let mut col = div()
            .w(px(self.nav.sidebar_w))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(t.colors.window)
            .pb(px(8.))
            .child(self.render_sidebar_header(cx))
            .child(self.render_nav_link(
                "nav-inbox",
                "inbox",
                i18n::t(i18n::MAC_SHELL_INBOX),
                spot == Some(NavSpot::Inbox),
                Some(unread),
                View::Inbox,
                cx,
            ))
            .child(self.render_nav_link(
                "nav-my",
                "focus",
                i18n::t(i18n::MAC_SHELL_MY_ISSUES),
                spot == Some(NavSpot::MyIssues),
                None,
                View::MyIssues,
                cx,
            ))
            .child(self.render_nav_link(
                "nav-agent",
                "bot",
                i18n::t(i18n::MAC_SHELL_AGENT),
                spot == Some(NavSpot::Agent),
                None,
                View::Agent(None),
                cx,
            ));
        // The row comes with the first draft and leaves with the last.
        let drafts = (!self.drafts().is_empty()).then(|| {
            self.render_nav_link(
                "nav-drafts",
                "square-pen",
                i18n::t(i18n::MAC_SHELL_DRAFTS),
                spot == Some(NavSpot::Drafts),
                None,
                View::Drafts,
                cx,
            )
        });
        col = col.children(drafts);
        let mut body = div()
            .id("sidebar-scroll")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_y_scroll();
        let hidden = &self.settings.prefs.sidebar_hidden;
        let show_members = !hidden.iter().any(|h| h == "members");
        body = body.child(self.render_section_label(
            i18n::t(i18n::MAC_SHELL_WORKSPACE),
            SECTION_WORKSPACE,
            cx,
        ));
        let mut workspace = vec![
            self.render_nav_link(
                "nav-initiatives",
                "target",
                i18n::t(i18n::MAC_SHELL_INITIATIVES),
                spot == Some(NavSpot::Initiatives),
                None,
                View::Initiatives,
                cx,
            ),
            self.render_nav_link(
                "nav-projects",
                "box",
                i18n::t(i18n::MAC_SHELL_PROJECTS),
                spot == Some(NavSpot::Projects),
                None,
                View::Projects,
                cx,
            ),
        ];
        workspace.push(self.render_nav_link(
            "nav-documents",
            "file-text",
            i18n::t(i18n::MAC_SHELL_DOCUMENTS),
            spot == Some(NavSpot::Documents),
            None,
            View::Documents(None),
            cx,
        ));
        if show_members {
            workspace.push(self.render_nav_link(
                "nav-members",
                "users",
                i18n::t(i18n::MAC_SHELL_MEMBERS),
                spot == Some(NavSpot::Members),
                None,
                View::Settings(SettingsPage::Members),
                cx,
            ));
        }
        workspace.push(self.render_nav_link(
            "nav-views",
            "layers",
            i18n::t(i18n::MAC_SHELL_VIEWS),
            spot == Some(NavSpot::Views),
            None,
            View::Views,
            cx,
        ));
        workspace.push(self.render_more_row(spot == Some(NavSpot::More), cx));
        body = body.child(fold_rows(
            "workspace-rows",
            self.nav.is_open(SECTION_WORKSPACE),
            workspace,
        ));
        body = body.children(self.render_favorites_section(cx));
        body = body.children(self.render_views_section(cx));
        body = body.child(self.render_section_label(
            i18n::t(i18n::MAC_SHELL_YOUR_TEAMS),
            SECTION_TEAMS,
            cx,
        ));
        let mut folders = vec![];
        for (depth, team) in crate::data::teams_in_tree(&teams) {
            folders.extend(self.render_team_folder(team, depth, cx));
        }
        body = body.child(fold_rows(
            "team-folders",
            self.nav.is_open(SECTION_TEAMS),
            folders,
        ));
        // Only admins may invite; for everyone else the row would lead nowhere.
        if self.settings_my_role() >= ROLE_ADMIN {
            body = body.child(div().h(px(10.)).flex_none()).child(
                self.nav_row_base(
                    "nav-invite",
                    "plus",
                    i18n::t(i18n::MAC_SHELL_INVITE_PEOPLE).into(),
                    false,
                    0.,
                    None,
                    true,
                    String::new(),
                    cx,
                    None,
                )
                .cursor_pointer()
                .on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| this.invite_people(window, cx)),
                ),
            );
        }
        col = col.child(body.with_scrollbar());
        col.child(self.render_sidebar_footer(cx)).into_any_element()
    }

    /// Workspace name (opens the switcher), search and new issue.
    fn render_sidebar_header(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let ws_name = match self.lookup.workspace_name.as_str() {
            "" => "Tracklet".to_string(),
            name => name.to_string(),
        };
        div()
            .h(px(44.))
            .mb(px(7.))
            .relative()
            .flex_none()
            .pl(px(18.))
            .pr(px(SIDE_X))
            .flex()
            .items_center()
            .child(
                div()
                    .size(px(20.))
                    .rounded(px(6.))
                    .bg(t.colors.accent)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon("check", 13., t.colors.accent_fg)),
            )
            .child(
                div()
                    .ml(px(8.))
                    .font_weight(FontWeight(500.))
                    .text_color(t.colors.text)
                    .child(ws_name),
            )
            .child(
                div()
                    .ml(px(4.))
                    .child(icon("chevron-down", 12., t.colors.text_meta)),
            )
            .child(
                div()
                    .id("ws-menu-hit")
                    .pressable(i18n::t(i18n::MAC_SHELL_SWITCH_WORKSPACE))
                    // First: it sets `relative`, which the position below must override.
                    .hover_bg(t.colors.row_hover, t.radii.md)
                    .absolute()
                    .left(px(12.))
                    .top(px(5.))
                    .w(px(150.))
                    .h(px(34.))
                    .rounded(t.radii.md)
                    .cursor_pointer()
                    .tooltip_with_shortcut(i18n::t(i18n::MAC_SHELL_SWITCH_WORKSPACE), Some("⌥⌘W"))
                    .child(ui::trigger_bounds("ws-menu-hit"))
                    .on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_workspace_menu(cx)),
                    ),
            )
            .children(shared::popover::leaving(
                self,
                cx,
                "ws-menu",
                |t| t.nav.ws_menu,
                |t, v| t.nav.ws_menu = v,
                |t, cx| t.render_workspace_switcher(cx),
            ))
            .child(div().flex_1())
            .child(
                self.render_icon_button("search-btn", "search", self.view == View::Search, cx)
                    .tooltip_with_shortcut(i18n::t(i18n::MAC_SHELL_SEARCH), Some("/"))
                    .on_click(
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.open_search(window, cx)
                        }),
                    ),
            )
            .child(div().w(px(6.)))
            .child(
                self.render_icon_button("new-issue", "square-pen", true, cx)
                    .tooltip_with_shortcut(i18n::t(i18n::MAC_SHELL_NEW_ISSUE), Some("C"))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.open_create(None, window, cx)
                    })),
            )
            .into_any_element()
    }

    /// "Invite people": the members page with the invite dialog open.
    pub(crate) fn invite_people(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_settings_page(SettingsPage::Members, window, cx);
        self.open_invite(window, cx);
    }
}
