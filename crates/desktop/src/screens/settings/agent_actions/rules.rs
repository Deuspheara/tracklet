//! The admin's rules: whether agents act, who reaches pull requests, the limits, and the
//! dialog that changes one.
//!
//! Owns: `render_agent_rules`, `render_agent_limit_dialog`.
//! Entry points: called by `render_agent_actions_page` and the settings dialog dispatch.
//! Depends on: `services::api_ai`, `words`, `widgets` (`settings_menu`).
use super::super::*;
use crate::i18n;
use crate::screens::shared::agent_words::{self as words, LIMITS, LimitKind};
use crate::services::api_ai::{AgentRules, Limit, PullAccess, RulesChange};
use gpui::Div;

const PULLS: &str = "agent-pull-access";

impl Tracklet {
    pub(super) fn render_agent_rules(&self, rules: &AgentRules, cx: &mut Context<Self>) -> Div {
        let (on, confirm) = (rules.enabled, rules.confirm_writes);
        let enabled = toggle("agent-enabled", on, false, cx)
            .accessibility_label(i18n::t(i18n::MAC_INTEGRATIONS_AGENTS_MAY_ACT))
            .on_change(ui::changed(cx, move |this: &mut Self, _, _, cx| {
                this.set_agent_rules(RulesChange::Enabled(!on), cx)
            }));
        let every = toggle("agent-confirm", confirm, false, cx)
            .accessibility_label(i18n::t(i18n::MAC_INTEGRATIONS_APPROVE_EVERY_CHANGE))
            .on_change(ui::changed(cx, move |this: &mut Self, _, _, cx| {
                this.set_agent_rules(RulesChange::ConfirmWrites(!confirm), cx)
            }));
        let unasked_on = rules.link_without_approval == Some(true);
        let unasked = rules.link_without_approval.map(|_| {
            let switch = toggle("agent-unasked", unasked_on, confirm, cx)
                .accessibility_label(i18n::t(
                    i18n::MAC_INTEGRATIONS_LINK_PULL_REQUESTS_WITHOUT_APPROVAL,
                ))
                .on_change(ui::changed(cx, move |this: &mut Self, _, _, cx| {
                    this.set_agent_rules(RulesChange::LinkWithoutApproval(!unasked_on), cx)
                }));
            setting_row(
                i18n::t(i18n::MAC_INTEGRATIONS_LINK_PULL_REQUESTS_WITHOUT_APPROVAL),
                Some(if confirm {
                    i18n::t(i18n::MAC_INTEGRATIONS_UNASKED_OFF)
                } else {
                    i18n::t(i18n::MAC_INTEGRATIONS_UNASKED_ABOUT)
                }),
                probed(switch, "agent-unasked"),
                cx,
            )
            .into_any_element()
        });
        let open = self.settings.menu == Some(Menu::PullAccess);
        // Grows with its label: the French one is wider than 190.
        let pulls = select_button(PULLS, rules.pull_requests.label(), None, open, cx)
            .map(|d| d.min_w(px(190.)))
            .child(ui::trigger_bounds(PULLS))
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe(PULLS.to_string()))
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.settings.menu = (!open).then_some(Menu::PullAccess);
                cx.notify();
            }));
        let menu = open
            .then(|| self.render_pull_access_menu(rules.pull_requests, cx))
            .flatten();
        let mut rows = vec![
            setting_row(
                i18n::t(i18n::MAC_INTEGRATIONS_AGENTS_MAY_ACT),
                Some(i18n::t(if on {
                    i18n::MAC_INTEGRATIONS_ON_AGENTS_CAN_ACT
                } else {
                    i18n::MAC_INTEGRATIONS_OFF_EVERY_ACTION_IS_REFUSED
                })),
                probed(enabled, "agent-enabled"),
                cx,
            )
            .into_any_element(),
            setting_row(
                i18n::t(i18n::MAC_INTEGRATIONS_APPROVE_EVERY_CHANGE),
                Some(i18n::t(i18n::MAC_INTEGRATIONS_EVEN_ASINGLE_ONE_WAITS_FOR)),
                probed(every, "agent-confirm"),
                cx,
            )
            .into_any_element(),
            setting_row(
                i18n::t(i18n::MAC_INTEGRATIONS_PULL_REQUESTS_THROUGH_AGENTS),
                Some(i18n::t(i18n::MAC_INTEGRATIONS_PULLS_ABOUT)),
                pulls.into_any_element(),
                cx,
            )
            .into_any_element(),
        ];
        // Under "Approve every change", which wins over it.
        if let Some(row) = unasked {
            rows.insert(2, row);
        }
        div()
            .child(section_head(
                i18n::t(i18n::MAC_INTEGRATIONS_RULES),
                Some(i18n::t(i18n::MAC_INTEGRATIONS_WHAT_AGENTS_MAY_DO_IN_THIS)),
                cx,
            ))
            .child(card(rows, cx))
            .child(self.render_agent_limits(
                rules,
                true,
                i18n::t(i18n::MAC_INTEGRATIONS_RUN_LIMITS),
                i18n::t(i18n::MAC_INTEGRATIONS_A_RUN_THAT_REACHES_ONE_STOPS),
                cx,
            ))
            .child(self.render_agent_limits(
                rules,
                false,
                i18n::t(i18n::MAC_INTEGRATIONS_WITHOUT_APPROVAL),
                if unasked_on {
                    i18n::t(i18n::MAC_INTEGRATIONS_RULES_LIMITS)
                } else {
                    i18n::t(i18n::MAC_INTEGRATIONS_PAST_THESE_APERSON_IS_ASKED)
                },
                cx,
            ))
            .children(menu)
    }

    fn render_pull_access_menu(
        &self,
        current: PullAccess,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let items = PullAccess::ALL
            .into_iter()
            .enumerate()
            .map(|(i, access)| {
                settings_menu_item(
                    ("agent-access", i),
                    access.label(),
                    false,
                    Some(access == current),
                    cx,
                    move |this, _, cx| this.set_agent_rules(RulesChange::PullRequests(access), cx),
                )
            })
            .collect();
        settings_menu(
            i18n::t(i18n::MAC_INTEGRATIONS_WHO_REACHES_PULL_REQUESTS),
            PULLS,
            270.,
            true,
            items,
            cx,
        )
    }

    /// The limits of one kind, each a value that opens its dialog.
    fn render_agent_limits(
        &self,
        rules: &AgentRules,
        of_runs: bool,
        title: &str,
        about: &str,
        cx: &mut Context<Self>,
    ) -> Div {
        let rows: Vec<AnyElement> = LIMITS
            .iter()
            .filter(|kind| kind.of_runs == of_runs)
            .filter_map(|kind| Some(self.render_agent_limit(kind, rules.limit(kind.key)?, cx)))
            .collect();
        if rows.is_empty() {
            return div();
        }
        div()
            .child(section_head(title, Some(about), cx))
            .child(card(rows, cx))
    }

    fn render_agent_limit(
        &self,
        kind: &'static LimitKind,
        limit: &Limit,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = kind.key;
        let value = words::said(kind, limit.value);
        let change = button(
            SharedString::from(format!("agent-limit-{key}")),
            value.clone(),
            BtnKind::Secondary,
            false,
            cx,
        )
        .accessibility_label(i18n::fill(
            &i18n::fill(
                i18n::t(i18n::MAC_INTEGRATIONS_CHANGE_VALUE),
                "title",
                i18n::t(kind.title),
            ),
            "value",
            &value,
        ))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.open_agent_limit(key, window, cx)
        }));
        setting_row(
            i18n::t(kind.title),
            Some(&words::explain(kind, limit)),
            change.into_any_element(),
            cx,
        )
        .into_any_element()
    }

    pub(crate) fn render_agent_limit_dialog(
        &mut self,
        key: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let rules = self.settings.agents.current().map(|o| o.rules.clone());
        let found = words::limit_kind(key).zip(rules.as_ref().and_then(|r| r.limit(key)));
        let title = words::limit_kind(key)
            .map_or(i18n::t(i18n::MAC_INTEGRATIONS_LIMIT), |k| i18n::t(k.title));
        let about = found.map(|(kind, limit)| words::explain(kind, limit));
        let changed = found.is_some_and(|(_, limit)| limit.own.is_some());
        let error = self.settings.error.clone();
        let state = FieldState {
            error: error.is_some(),
            disabled: false,
        };
        let reset =
            changed.then(|| {
                button(
                    "agent-limit-reset",
                    i18n::t(i18n::MAC_INTEGRATIONS_USE_THE_DEFAULT),
                    BtnKind::Ghost,
                    false,
                    cx,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.reset_agent_limit(key, None, cx)
                }))
                .into_any_element()
            });
        let close = self.render_dialog_close_button(cx);
        dialog_card(440., title, close, cx)
            .child(
                div()
                    .p(px(20.))
                    .pt(px(8.))
                    .child(
                        div()
                            .mb(px(12.))
                            .text_size(t.text.body)
                            .line_height(px(20.))
                            .text_color(t.colors.text_secondary)
                            .children(about),
                    )
                    .child(probed(
                        text_field(
                            "agent-limit-field",
                            self.settings.limit_value.focused,
                            &self.settings.limit_value.input,
                            None,
                            None,
                            state,
                            None,
                            cx,
                        ),
                        "agent-limit-field",
                    ))
                    .children(error.map(|e| field_error(e, cx)))
                    .child(self.render_dialog_footer(
                        reset,
                        i18n::t(i18n::MAC_INTEGRATIONS_SAVE),
                        BtnKind::Primary,
                        false,
                        cx,
                    )),
            )
            .into_any_element()
    }
}

/// A control with its place recorded, so that captures and tests can aim at it.
fn probed(el: impl IntoElement, key: &'static str) -> AnyElement {
    div()
        .child(el)
        .when(ui::probes_enabled(), |d| {
            d.child(ui::probe(key.to_string()))
        })
        .into_any_element()
}
