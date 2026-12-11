//! Estimate scale of a team (synced `TeamEstimate` row, admins only).
//!
//! Owns: `render_team_estimates`, `set_team_estimate_scale`.
//! Entry points: the team detail page. Depends on: `app::EstimateScale`; the effective scale is
//! `Tracklet::estimate_scale` (the environment variable overrides the stored one).
use super::*;
use crate::app::EstimateScale;
use crate::i18n;

impl Tracklet {
    /// Store the scale for `team`; existing estimates keep their numbers.
    pub(crate) fn set_team_estimate_scale(
        &mut self,
        team: Uuid,
        scale: EstimateScale,
        cx: &mut Context<Self>,
    ) {
        if self.settings_my_role() < ROLE_ADMIN || self.team_estimate_setting(team) == scale {
            return;
        }
        let id = team_estimate_id(team);
        let exists = self
            .sync
            .read(|c| c.pool.get(ModelKind::TeamEstimate, id).is_some());
        let op = if exists {
            Op::Update {
                model: ModelKind::TeamEstimate,
                id,
                fields: Fields::from([("scale".to_string(), Value::Int(scale.to_model()))]),
            }
        } else {
            let row = TeamEstimate {
                id,
                team_id: team,
                scale: scale.to_model(),
            };
            Op::Insert {
                model: ModelKind::TeamEstimate,
                id,
                fields: model::Entity::to_fields(&row),
            }
        };
        self.mutate(vec![op], cx);
        self.settings_toast(i18n::fill(
            i18n::t(i18n::MAC_SETTINGS_ESTIMATES_USE),
            "scale",
            scale.name(),
        ));
    }

    pub(crate) fn render_team_estimates(
        &mut self,
        team: Uuid,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let admin = self.settings_my_role() >= ROLE_ADMIN;
        let forced = EstimateScale::from_env();
        let current = self.team_estimate_setting(team);
        let effective = self.estimate_scale(Some(team));
        let values = effective
            .values()
            .iter()
            .map(|v| effective.short(*v))
            .collect::<Vec<_>>()
            .join(", ");
        let desc = if let Some(s) = forced {
            i18n::fill(
                &i18n::fill(i18n::t(i18n::MAC_SETTINGS_SCALE_FORCED), "scale", s.name()),
                "values",
                &values,
            )
        } else if admin {
            i18n::fill(i18n::t(i18n::MAC_SETTINGS_SCALE_OFFERED), "values", &values)
        } else {
            i18n::fill(i18n::t(i18n::MAC_SETTINGS_SCALE_ADMINS), "values", &values)
        };
        let mut bar = segmented_bar("seg-estimate-scale", cx);
        for (i, s) in EstimateScale::ALL.into_iter().enumerate() {
            let seg = segment(("estimate-scale", i), s.name(), current == s, cx);
            let seg = if admin {
                seg.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.set_team_estimate_scale(team, s, cx)
                }))
            } else {
                seg.cursor_default().opacity(0.5)
            };
            bar = bar.child(seg);
        }
        div()
            .child(section_head(
                i18n::t(i18n::MAC_SETTINGS_ESTIMATES),
                None,
                cx,
            ))
            .child(card(
                vec![
                    setting_row(
                        i18n::t(i18n::MAC_SETTINGS_ESTIMATE_SCALE),
                        Some(&desc),
                        bar.into_any_element(),
                        cx,
                    )
                    .into_any_element(),
                ],
                cx,
            ))
            .into_any_element()
    }
}
