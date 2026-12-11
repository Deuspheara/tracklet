//! Rows of the members table: member rows, pending invitation rows and the empty state.
//!
//! Owns: `member_row_view`, `invited_row_view`, `settings_empty`.
//! Entry points: used by `members_page`.
//! Depends on: `members` (parent).
use super::*;
use crate::i18n;
use crate::services::api_admin::PendingInvite;

impl Tracklet {
    /// Member row view.
    pub(crate) fn render_member_row(
        &self,
        m: &MemberRow,
        am_admin: bool,
        menu: &Option<Menu>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let group: SharedString = format!("mrow-{}", m.id.as_u128() as usize).into();
        let open = *menu == Some(Menu::Member(m.id));
        let uid = m.id;
        let can_edit = am_admin && m.role < ROLE_OWNER;
        let my_role = self.settings_my_role();
        let status = if m.agent {
            i18n::t(i18n::MAC_SETTINGS_AGENT).to_string()
        } else {
            role_label(m.role).to_string()
        };
        let name_cell = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(avatar(&m.name, m.agent, 24.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(t.text.body)
                            .font_weight(FontWeight(500.))
                            .text_color(t.colors.text)
                            .child(m.name.clone()),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child(m.handle.clone()),
                    ),
            );
        let more =
            (can_edit || (am_admin && m.role >= ROLE_OWNER && my_role >= ROLE_OWNER)).then(|| {
                let items: Vec<ui::NavItem> = if open {
                    let mut v: Vec<ui::NavItem> = vec![];
                    if !m.agent {
                        for r in [ROLE_ADMIN, ROLE_MEMBER, ROLE_GUEST] {
                            let membership = m.membership;
                            v.push(settings_menu_item(
                                ("member-role", r as usize),
                                i18n::fill(
                                    i18n::t(i18n::MAC_SETTINGS_MAKE_ROLE),
                                    "role",
                                    role_label(r).to_lowercase(),
                                ),
                                false,
                                Some(m.role == r),
                                cx,
                                move |this, _, cx| this.set_member_role(uid, membership, r, cx),
                            ));
                        }
                    }
                    if uid != self.me {
                        v.push(settings_menu_item(
                            "member-remove",
                            i18n::t(i18n::MAC_SETTINGS_REMOVE_FROM_WORKSPACE),
                            true,
                            None,
                            cx,
                            move |this, _, _| {
                                this.settings.dialog =
                                    Some(Dialog::Confirm(Confirm::RemoveMember(uid)));
                            },
                        ));
                    }
                    v
                } else {
                    vec![]
                };
                div()
                    .absolute()
                    .right(px(-32.))
                    .top(px(13.))
                    .child(
                        div()
                            .id(eid("member-more", uid))
                            .pressable(i18n::t(i18n::MAC_SETTINGS_MEMBER_ACTIONS))
                            .size(px(24.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .cursor_pointer()
                            .when(!open, |d| {
                                d.opacity(0.).group_hover(group.clone(), |s| s.opacity(1.))
                            })
                            .hover_bg(t.colors.control_active, t.radii.pill)
                            .focusable()
                            .focus_visible(|s| {
                                s.border_1().border_color(t.colors.border_focus).opacity(1.)
                            })
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.settings.menu = (this.settings.menu
                                    != Some(Menu::Member(uid)))
                                .then_some(Menu::Member(uid));
                                cx.notify();
                            }))
                            .child(ui::trigger_bounds(format!("member-more-{uid}")))
                            .child(icon("ellipsis", 16., t.colors.text_secondary)),
                    )
                    .children(
                        open.then(|| {
                            settings_menu(
                                i18n::t(i18n::MAC_SETTINGS_MEMBER_ACTIONS),
                                &format!("member-more-{uid}"),
                                200.,
                                true,
                                items,
                                cx,
                            )
                        })
                        .flatten(),
                    )
            });
        table_row(eid("member-row", m.id), 50., cx)
            .group(group)
            .relative()
            .child(name_cell)
            .child(
                div()
                    .w(px(175.))
                    .flex_none()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .pr(px(8.))
                    .text_size(t.text.small)
                    .text_color(t.colors.text_secondary)
                    .child(m.email.clone()),
            )
            .child(
                div()
                    .w(px(139.))
                    .flex_none()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_secondary)
                    .child(status),
            )
            .child(
                div()
                    .w(px(83.))
                    .flex_none()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_secondary)
                    .child(fmt_day(m.joined / 86_400_000)),
            )
            .child(
                div()
                    .w(px(78.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_size(t.text.small)
                    .text_color(t.colors.text_secondary)
                    .children(
                        m.online
                            .then(|| div().size(px(6.)).rounded_full().bg(t.colors.ok)),
                    )
                    .children(
                        m.online
                            .then(|| i18n::t(i18n::MAC_SETTINGS_ONLINE).to_string()),
                    ),
            )
            .children(more)
            .into_any_element()
    }

    /// A pending invitation: who, role, when, and the copy-link / revoke actions.
    pub(crate) fn render_invited_row(
        &self,
        i: usize,
        inv: &PendingInvite,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let email = inv.email.clone();
        let initials: String = email.chars().take(2).collect::<String>().to_uppercase();
        let group: SharedString = format!("irow-{i}").into();
        let expires = i18n::fill(
            i18n::t(i18n::MAC_SETTINGS_EXPIRES),
            "date",
            fmt_day(inv.expires_at / 86_400_000),
        );
        let detail = match &inv.invited_by {
            Some(by) => i18n::fill(
                &i18n::fill(i18n::t(i18n::MAC_SETTINGS_INVITED_BY), "expires", &expires),
                "name",
                by,
            ),
            None => expires,
        };
        let action = |id: &'static str,
                      glyph: &'static str,
                      tooltip: &'static str,
                      confirm: Confirm,
                      cx: &mut Context<Self>| {
            div()
                .id((id, i))
                .pressable(tooltip)
                .size(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .opacity(0.)
                .group_hover(group.clone(), |s| s.opacity(1.))
                .hover_bg(t.colors.control_active, t.radii.pill)
                .focusable()
                .focus_visible(|s| s.border_1().border_color(t.colors.border_focus).opacity(1.))
                .tooltip_with_shortcut(tooltip, None)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.open_remote_confirm(confirm.clone(), cx)
                }))
                .child(icon(glyph, 14., t.colors.text_secondary))
        };
        let link = Confirm::InviteLink {
            id: inv.id,
            email: email.clone(),
        };
        let revoke = Confirm::RevokeInvite {
            id: inv.id,
            email: email.clone(),
        };
        let actions = div()
            .w(px(78.))
            .flex_none()
            .flex()
            .justify_end()
            .gap(px(4.))
            .child(action(
                "invite-link",
                "copy",
                i18n::t(i18n::MAC_SETTINGS_COPY_INVITE_LINK),
                link,
                cx,
            ))
            .child(action(
                "invite-revoke",
                "x",
                i18n::t(i18n::MAC_SETTINGS_REVOKE_INVITATION),
                revoke,
                cx,
            ));
        table_row(("invited-row", i), 50., cx)
            .group(group.clone())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        div()
                            .size(px(24.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .border_1()
                            .border_color(t.colors.border_strong)
                            .text_size(t.text.micro)
                            .text_color(t.colors.text_tertiary)
                            .child(initials),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(
                                div()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(t.text.body)
                                    .font_weight(FontWeight(500.))
                                    .text_color(t.colors.text)
                                    .child(email.clone()),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(t.text.small)
                                    .text_color(t.colors.text_tertiary)
                                    .child(detail),
                            ),
                    ),
            )
            .child(
                div()
                    .w(px(175.))
                    .flex_none()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .pr(px(8.))
                    .text_size(t.text.small)
                    .text_color(t.colors.text_secondary)
                    .child(email),
            )
            .child(
                div()
                    .w(px(139.))
                    .flex_none()
                    .flex()
                    .gap(px(4.))
                    .text_size(t.text.small)
                    .text_color(t.colors.text_secondary)
                    .child(role_label(inv.role))
                    .child(
                        div()
                            .text_color(t.colors.text_quaternary)
                            .child(i18n::t(i18n::MAC_SETTINGS_INVITED)),
                    ),
            )
            .child(
                div()
                    .w(px(83.))
                    .flex_none()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_secondary)
                    .child(fmt_day(inv.created_at / 86_400_000)),
            )
            .child(actions)
            .into_any_element()
    }

    /// Empty-search state shared by members and labels.
    pub(crate) fn render_settings_empty(
        &self,
        msg: &str,
        action: &'static str,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        div()
            .mt(px(76.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(16.))
            .child(empty_globe(cx))
            .child(
                div()
                    .text_size(t.text.body)
                    .text_color(t.colors.text_secondary)
                    .child(msg.to_string()),
            )
            .child(
                div()
                    .id("empty-action")
                    .pressable(action)
                    .h(px(24.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .rounded_full()
                    .border_1()
                    .border_dashed()
                    .border_color(t.colors.border_strong)
                    .text_size(t.text.body)
                    .text_color(t.colors.text)
                    .cursor_pointer()
                    .hover_bg(t.colors.row_hover, t.radii.pill)
                    .focusable()
                    .focus_visible(|s| s.border_color(t.colors.border_focus))
                    .on_click(on_click)
                    .child(action)
                    .child(icon("x", 12., t.colors.text_secondary)),
            )
            .into_any_element()
    }
}
