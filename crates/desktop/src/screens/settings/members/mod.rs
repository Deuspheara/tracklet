//! Members settings page: workspace memberships table plus the pending invitations (admins).
//!
//! Owns: `members_page`, `MemberRow`, `role_name`.
//! Entry points: `members_page` (dispatched from `settings/mod.rs`).
//! Depends on: `rows`, `invite`, `actions`.
mod actions;
mod invite;
mod rows;

use super::*;

/// `ROLE_NAMES` constant.
pub(crate) const ROLE_NAMES: [&str; 4] = ["Guest", "Member", "Admin", "Owner"];
/// `FILTERS` constant.
pub(crate) const FILTERS: [&str; 5] = ["All", "Admins", "Members", "Guests", "Agents"];

/// `MemberRow` state.
pub(crate) struct MemberRow {
    id: Uuid,
    name: String,
    handle: String,
    email: String,
    role: i64,
    membership: Option<Uuid>,
    joined: i64,
    agent: bool,
    online: bool,
}

/// Role name.
pub fn role_name(r: i64) -> &'static str {
    ROLE_NAMES[r.clamp(0, 3) as usize]
}

impl Tracklet {
    fn member_rows(&self) -> Vec<MemberRow> {
        let l = self.lookup.clone();
        let me = self.me;
        let roles: BTreeMap<Uuid, (Uuid, i64)> = self.sync.read(|c| {
            c.pool
                .all(ModelKind::Membership)
                .filter(|r| r.id_field("team_id").is_none())
                .filter_map(|r| Some((r.id_field("user_id")?, (r.id, r.int("role")))))
                .collect()
        });
        let created: BTreeMap<Uuid, i64> = self.sync.read(|c| {
            c.pool
                .all(ModelKind::User)
                .map(|r| (r.id, r.int("created_at")))
                .collect()
        });
        let mut v: Vec<MemberRow> = l
            .users
            .values()
            .filter(|u| roles.is_empty() || roles.contains_key(&u.id))
            .map(|u| {
                let (membership, role) = roles
                    .get(&u.id)
                    .map_or((None, ROLE_MEMBER), |(m, r)| (Some(*m), *r));
                MemberRow {
                    id: u.id,
                    name: u.name.clone(),
                    handle: u.email.split('@').next().unwrap_or_default().to_string(),
                    email: u.email.clone(),
                    role,
                    membership,
                    joined: created.get(&u.id).copied().unwrap_or(0),
                    agent: u.is_agent,
                    online: u.id == me,
                }
            })
            .collect();
        v.sort_by_key(|m| m.name.to_lowercase());
        if self.settings.sort_desc {
            v.reverse();
        }
        v
    }

    /// Members page.
    pub(crate) fn render_members_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let q = self
            .settings
            .member_q
            .input
            .read(cx)
            .text()
            .trim()
            .to_lowercase();
        let filter = self.settings.member_filter;
        let am_admin = self.settings_my_role() >= ROLE_ADMIN;
        let rows: Vec<MemberRow> = self
            .member_rows()
            .into_iter()
            .filter(|m| {
                q.is_empty()
                    || m.name.to_lowercase().contains(&q)
                    || m.email.to_lowercase().contains(&q)
            })
            .filter(|m| match filter {
                1 => m.role >= ROLE_ADMIN && !m.agent,
                2 => m.role == ROLE_MEMBER && !m.agent,
                3 => m.role == ROLE_GUEST && !m.agent,
                4 => m.agent,
                _ => true,
            })
            .collect();
        // Only admins may see them (the server answers 403 to everyone else).
        let invited: Vec<_> = self
            .settings
            .invites
            .items
            .iter()
            .filter(|_| am_admin)
            .filter(|i| q.is_empty() || i.email.to_lowercase().contains(&q))
            .filter(|i| match filter {
                0 => true,
                1 => i.role >= ROLE_ADMIN,
                2 => i.role == ROLE_MEMBER,
                3 => i.role == ROLE_GUEST,
                _ => false,
            })
            .cloned()
            .collect();
        let invites_status = am_admin
            .then(|| {
                self.render_remote_status(
                    &self.settings.invites.clone(),
                    "pending invitations",
                    SettingsPage::Members,
                    cx,
                )
            })
            .flatten();
        let menu_open = self.settings.menu.clone();

        // toolbar
        let q_empty = q.is_empty();
        let clear = (!q_empty).then(|| {
            div()
                .id("member-q-clear")
                .pressable("Clear search")
                .size(px(16.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .rounded(t.radii.sm)
                .hover_bg(t.colors.row_hover, t.radii.sm)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.settings
                        .member_q
                        .input
                        .update(cx, |i, cx| i.set_text("", cx));
                    cx.notify();
                }))
                .child(icon("x", 14., t.colors.text_tertiary))
                .into_any_element()
        });
        let search = text_field(
            "member-q",
            self.settings.member_q.focused,
            &self.settings.member_q.input,
            Some("search"),
            clear,
            FieldState::default(),
            None,
            cx,
        )
        .w(px(300.))
        .h(px(32.))
        .text_size(t.text.body);
        let filter_btn = div()
            .relative()
            .child(
                select_button(
                    "member-filter",
                    FILTERS[filter],
                    None,
                    menu_open == Some(Menu::MemberFilter),
                    cx,
                )
                .h(px(28.))
                .gap(px(8.))
                .child(ui::trigger_bounds("member-filter"))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.settings.menu = (this.settings.menu != Some(Menu::MemberFilter))
                        .then_some(Menu::MemberFilter);
                    cx.notify();
                })),
            )
            .children(
                (menu_open == Some(Menu::MemberFilter))
                    .then(|| {
                        let items = FILTERS
                            .iter()
                            .enumerate()
                            .map(|(i, n)| {
                                settings_menu_item(
                                    ("member-filter-item", i),
                                    *n,
                                    false,
                                    Some(i == filter),
                                    cx,
                                    move |this, _, _| this.settings.member_filter = i,
                                )
                            })
                            .collect();
                        settings_menu("Member filter", "member-filter", 140., false, items, cx)
                    })
                    .flatten(),
            );
        let toolbar = div()
            .mt(px(14.))
            .h(px(32.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(search)
            .child(filter_btn)
            .child(div().flex_1())
            .child(
                button("member-export", "Export CSV", BtnKind::Secondary, false, cx)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.export_members(cx))),
            )
            .child(
                button("member-invite", "Invite", BtnKind::Primary, !am_admin, cx).on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| this.open_invite(window, cx)),
                ),
            );

        if rows.is_empty() && invited.is_empty() {
            let body = self.render_settings_empty(
                "No matching members",
                "Clear filter",
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.settings
                        .member_q
                        .input
                        .update(cx, |i, cx| i.set_text("", cx));
                    this.settings.member_filter = 0;
                    cx.notify();
                }),
                cx,
            );
            return self.render_settings_frame(
                "Members",
                false,
                div().child(toolbar).child(body).into_any_element(),
                cx,
            );
        }

        // table
        let arrow = if self.settings.sort_desc {
            "\u{2191}"
        } else {
            "\u{2193}"
        };
        let head = div()
            .mt(px(16.))
            .h(px(32.))
            .flex()
            .items_center()
            .child(
                th(format!("Name {arrow}"), cx)
                    .id("member-sort")
                    .pressable("Sort by name")
                    .flex_1()
                    .cursor_pointer()
                    .hover(|d| d.text_color(t.colors.text))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.settings.sort_desc = !this.settings.sort_desc;
                        cx.notify();
                    })),
            )
            .child(th("Email", cx).w(px(175.)))
            .child(th("Status", cx).w(px(139.)))
            .child(th("Joined", cx).w(px(83.)))
            .child(th("Last seen", cx).w(px(78.)));
        let mut table = div().flex().flex_col().child(head);
        let mut actives: Vec<AnyElement> = vec![];
        for m in &rows {
            actives.push(self.render_member_row(m, am_admin, &menu_open, cx));
        }
        table = table
            .child(group_row("Active", rows.len(), 32., cx))
            .children(actives);
        if !invited.is_empty() {
            table = table.child(group_row("Pending invitations", invited.len(), 32., cx));
            for (i, inv) in invited.iter().enumerate() {
                table = table.child(self.render_invited_row(i, inv, cx));
            }
        }
        let table = table.children(invites_status);
        self.render_settings_frame(
            "Members",
            false,
            div().child(toolbar).child(table).into_any_element(),
            cx,
        )
    }
}
