//! Who is in a team. Only members see a team and its issues, so this is where access is given
//! and taken back.
//!
//! Owns: `render_team_members`, `add_team_member`, `remove_team_member`.
//! Depends on: `widgets` (`settings_menu`).
use super::*;
use crate::i18n;
use model::{Membership, ROLE_MEMBER};

impl Tracklet {
    /// The people and agents of a team with their membership rows, by name.
    pub(crate) fn team_members(&self, team: Uuid) -> Vec<(Uuid, Uuid)> {
        let mut v: Vec<(Uuid, Uuid)> = self.sync.read(|c| {
            c.pool
                .by_index(ModelKind::Membership, "team_id", team)
                .filter_map(|r| Some((r.id_field("user_id")?, r.id)))
                .collect()
        });
        v.sort_by_cached_key(|(user, _)| (self.lookup.user_name(*user).to_lowercase(), *user));
        v
    }

    /// Workspace members who are not in the team, by name.
    fn outside_team(&self, team: Uuid) -> Vec<Uuid> {
        let inside = self.team_members(team);
        let mut v: Vec<Uuid> = self
            .lookup
            .users
            .keys()
            .copied()
            .filter(|u| !inside.iter().any(|m| m.0 == *u))
            .collect();
        v.sort_by_cached_key(|u| (self.lookup.user_name(*u).to_lowercase(), *u));
        v
    }

    pub(crate) fn add_team_member(&mut self, team: Uuid, user: Uuid, cx: &mut Context<Self>) {
        let id = self.sync.with_core(|c| c.new_id());
        let row = Membership {
            id,
            user_id: user,
            team_id: Some(team),
            role: ROLE_MEMBER,
        };
        let op = Op::Insert {
            model: ModelKind::Membership,
            id,
            fields: row.to_fields(),
        };
        self.mutate(vec![op], cx);
        cx.notify();
    }

    pub(crate) fn remove_team_member(&mut self, membership: Uuid, cx: &mut Context<Self>) {
        let op = Op::Delete {
            model: ModelKind::Membership,
            id: membership,
        };
        self.mutate_with_undo_toast(
            vec![op],
            i18n::t(i18n::MAC_SETTINGS_REMOVED_FROM_THE_TEAM).into(),
            cx,
        );
    }

    pub(super) fn render_team_members(&mut self, tid: Uuid, cx: &mut Context<Self>) -> Div {
        let admin = self.settings_my_role() >= ROLE_ADMIN;
        let mut rows: Vec<AnyElement> = self
            .team_members(tid)
            .into_iter()
            .enumerate()
            .map(|(i, (user, membership))| self.render_team_member(i, user, membership, admin, cx))
            .collect();
        if rows.is_empty() {
            let none = setting_row(
                i18n::t(i18n::MAC_SETTINGS_NO_MEMBERS_YET),
                None,
                div().into_any_element(),
                cx,
            );
            rows.push(none.into_any_element());
        }
        let menu = Menu::TeamMember(tid);
        let open = self.settings.menu.as_ref() == Some(&menu);
        let outside = self.outside_team(tid);
        let add = (admin && !outside.is_empty()).then(|| {
            button(
                "team-add-member",
                i18n::t(i18n::MAC_SETTINGS_ADD_MEMBER),
                BtnKind::Secondary,
                false,
                cx,
            )
            .relative()
            .child(ui::trigger_bounds("team-add-member"))
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe("team-add-member".to_string()))
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.settings.menu = (!open).then(|| menu.clone());
                cx.notify();
            }))
        });
        let choices = open.then(|| {
            let items = outside
                .iter()
                .enumerate()
                .map(|(i, user)| {
                    let user = *user;
                    settings_menu_item(
                        ("team-member-choice", i),
                        self.lookup.user_name(user),
                        false,
                        None,
                        cx,
                        move |this, _, cx| this.add_team_member(tid, user, cx),
                    )
                })
                .collect();
            settings_menu(
                i18n::t(i18n::MAC_SETTINGS_ADD_AMEMBER),
                "team-add-member",
                240.,
                true,
                items,
                cx,
            )
        });
        let head = section_head(
            i18n::t(i18n::MAC_SETTINGS_MEMBERS),
            Some(i18n::t(i18n::MAC_SETTINGS_ONLY_MEMBERS_SEE_THIS_TEAM_AND)),
            cx,
        );
        div()
            .child(
                div()
                    .flex()
                    .items_end()
                    .child(div().flex_1().child(head))
                    .children(add.map(|b| div().mb(px(12.)).child(b))),
            )
            .child(card(rows, cx))
            .children(choices.flatten())
    }

    fn render_team_member(
        &mut self,
        i: usize,
        user: Uuid,
        membership: Uuid,
        admin: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let name = self.lookup.user_name(user);
        let agent = self.lookup.users.get(&user).is_some_and(|u| u.is_agent);
        // Leaving a team oneself would hide it, with no way back from here.
        let remove = (admin && user != self.me).then(|| {
            let key = format!("team-remove-{i}");
            ui::icon_btn(SharedString::from(key.clone()), "x", cx)
                .accessibility_label(i18n::fill(
                    i18n::t(i18n::MAC_SETTINGS_REMOVE_FROM_TEAM),
                    "name",
                    &name,
                ))
                .relative()
                .when(ui::probes_enabled(), |d| d.child(ui::probe(key)))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.remove_team_member(membership, cx)
                }))
        });
        div()
            .h(px(40.))
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(10.))
            .child(avatar(&name, agent, 20.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(t.text.body)
                    .text_color(t.colors.text)
                    .child(name),
            )
            .children(remove)
            .into_any_element()
    }
}
