//! A team's appearance (icon and colour) and, for a sub-team, what it takes from its parent.
//!
//! Owns: `render_team_look`, `set_team_look`.
//! Depends on: `data::team`, `widgets`.
use super::*;
use crate::data::{TEAM_ICONS, inherited_names};
use crate::i18n;
use crate::screens::shared::team_badge::team_badge;
use model::{TeamProfile, team_profile_id};

impl Tracklet {
    /// Give a team an icon (empty: its initial) and a colour (empty: its usual one).
    pub(crate) fn set_team_look(
        &mut self,
        team: Uuid,
        glyph: String,
        color: String,
        cx: &mut Context<Self>,
    ) {
        let id = team_profile_id(team);
        let model = ModelKind::TeamProfile;
        let exists = self.sync.read(|c| c.pool.get(model, id).is_some());
        let row = TeamProfile {
            id,
            team_id: team,
            parent_id: None,
            inherits: 0,
            icon: glyph,
            color,
        };
        let mut fields = row.to_fields();
        let op = if exists {
            fields.retain(|name, _| name == "icon" || name == "color");
            Op::Update { model, id, fields }
        } else {
            Op::Insert { model, id, fields }
        };
        self.mutate(vec![op], cx);
        cx.notify();
    }

    pub(super) fn render_team_look(&mut self, tid: Uuid, cx: &mut Context<Self>) -> Div {
        let t = theme(cx);
        let Some(team) = self.lookup.team(tid).cloned() else {
            return div();
        };
        let color = self
            .sync
            .read(|c| {
                c.pool
                    .get(ModelKind::TeamProfile, team_profile_id(tid))
                    .map(|r| r.str("color").to_string())
            })
            .unwrap_or_default();
        let admin = self.settings_my_role() >= ROLE_ADMIN;
        let glyphs: Vec<AnyElement> = std::iter::once("")
            .chain(TEAM_ICONS)
            .enumerate()
            .map(|(i, glyph)| {
                let on = team.icon == glyph;
                let label = if glyph.is_empty() {
                    i18n::t(i18n::MAC_SETTINGS_INITIAL)
                } else {
                    glyph
                };
                let key = format!("team-icon-{i}");
                let color = color.clone();
                let shown = TeamInfo {
                    icon: glyph.to_string(),
                    ..team.clone()
                };
                div()
                    .id(SharedString::from(key.clone()))
                    .pressable_selected(
                        i18n::fill(i18n::t(i18n::MAC_SETTINGS_ICON_NAMED), "name", label),
                        on,
                    )
                    .relative()
                    .when(ui::probes_enabled(), |d| d.child(ui::probe(key)))
                    .size(px(28.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(t.radii.md)
                    .cursor_pointer()
                    .when(on, |d| d.bg(t.colors.control_active))
                    .when(!on, |d| d.hover_bg(t.colors.row_hover, t.radii.md))
                    .child(team_badge(&shown, 18., cx))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if admin {
                            this.set_team_look(tid, glyph.to_string(), color.clone(), cx)
                        }
                    }))
                    .into_any_element()
            })
            .collect();
        let swatches: Vec<AnyElement> = COLOR_CHOICES
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let hex = hex_string(*c);
                let on = hex.eq_ignore_ascii_case(&color);
                let glyph = team.icon.clone();
                let key = format!("team-color-{i}");
                div()
                    .relative()
                    .when(ui::probes_enabled(), |d| d.child(ui::probe(key.clone())))
                    .child(
                        swatch(("team-swatch", i), parse_hex(&hex), on, cx).on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| {
                                if admin {
                                    this.set_team_look(tid, glyph.clone(), hex.clone(), cx)
                                }
                            },
                        )),
                    )
                    .into_any_element()
            })
            .collect();
        let parent = team
            .parent
            .and_then(|p| self.lookup.team(p))
            .map(|p| p.name.clone());
        let under = team.parent.map(|_| {
            let desc = i18n::fill(
                &i18n::fill(
                    i18n::t(i18n::MAC_SETTINGS_TAKES_FROM),
                    "what",
                    inherited_names(team.inherits),
                ),
                "team",
                parent
                    .as_deref()
                    .unwrap_or(i18n::t(i18n::MAC_SETTINGS_ITS_PARENT_TEAM)),
            );
            let row = setting_row(
                i18n::t(i18n::MAC_SETTINGS_SUB_TEAM),
                Some(&desc),
                div().into_any_element(),
                cx,
            );
            div()
                .mt(px(12.))
                .child(card(vec![row.into_any_element()], cx))
        });
        let appearance = card(
            vec![
                div()
                    .p(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(div().flex().flex_wrap().gap(px(4.)).children(glyphs))
                    .child(div().flex().flex_wrap().gap(px(6.)).children(swatches))
                    .into_any_element(),
            ],
            cx,
        );
        div()
            .child(section_head(
                i18n::t(i18n::MAC_SETTINGS_APPEARANCE),
                None,
                cx,
            ))
            .child(appearance)
            .children(under)
    }
}
