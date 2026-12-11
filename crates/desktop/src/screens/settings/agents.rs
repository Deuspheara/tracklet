//! The i18n::t(i18n::MAC_INTEGRATIONS_CODING_AGENTS) part of Preferences: which tools, their standing instructions and each
//! team's repository folder, all kept on this computer.
//!
//! Owns: `render_agent_preferences`. Entry points: the preferences page.
//! Depends on: `app/actions/agent.rs` (folder choice).
use super::*;
use crate::i18n;
use crate::services::agent::Tool;

impl Tracklet {
    pub(crate) fn render_agent_preferences(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let on = self.agent_tools();
        let tools = Tool::ALL
            .into_iter()
            .map(|tool| {
                let id = gpui::SharedString::from(format!("switch:agent-{}", tool.command()));
                let switch = toggle(id, on.contains(&tool), false, cx)
                    .accessibility_label(tool.name())
                    .on_change(ui::changed(cx, move |this: &mut Self, _, _, cx| {
                        this.settings_set_pref(
                            |p| match tool {
                                Tool::Claude => p.agents.claude = !p.agents.claude,
                                Tool::Codex => p.agents.codex = !p.agents.codex,
                            },
                            cx,
                        )
                    }));
                let desc = i18n::fill(
                    i18n::t(i18n::MAC_INTEGRATIONS_OFFERED_ON_ISSUES),
                    "command",
                    tool.command(),
                );
                setting_row(tool.name(), Some(&desc), switch.into_any_element(), cx)
                    .into_any_element()
            })
            .collect();
        let teams = self.lookup.teams.clone();
        let folders = teams
            .into_iter()
            .map(|team| {
                let id = team.id;
                let folder = self.settings.prefs.agents.folders.get(&id.to_string());
                let desc = folder
                    .map_or(
                        i18n::t(i18n::MAC_INTEGRATIONS_ASKED_THE_FIRST_TIME),
                        String::as_str,
                    )
                    .to_string();
                let choose = button(
                    eid("agent-folder", id),
                    i18n::t(i18n::MAC_INTEGRATIONS_CHOOSE_FOLDER),
                    BtnKind::Secondary,
                    false,
                    cx,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.choose_agent_folder(id, None, cx)
                }));
                setting_row(&team.name, Some(&desc), choose.into_any_element(), cx)
                    .into_any_element()
            })
            .collect();
        let notes = text_field(
            "agent-notes",
            self.settings.agent_notes.focused,
            &self.settings.agent_notes.input,
            None,
            None,
            FieldState::default(),
            Some(96.),
            cx,
        );
        div()
            .child(section_head(
                i18n::t(i18n::MAC_INTEGRATIONS_CODING_AGENTS),
                Some(i18n::t(i18n::MAC_INTEGRATIONS_START_AN_AGENT_ON_AN_ISSUE)),
                cx,
            ))
            .child(card(tools, cx))
            .child(section_head(
                i18n::t(i18n::MAC_INTEGRATIONS_STANDING_INSTRUCTIONS),
                Some(i18n::t(i18n::MAC_INTEGRATIONS_ADDED_TO_EVERY_PROMPT)),
                cx,
            ))
            .child(notes)
            .child(section_head(
                i18n::t(i18n::MAC_INTEGRATIONS_REPOSITORY_FOLDERS),
                Some(i18n::t(
                    i18n::MAC_INTEGRATIONS_WHERE_THE_AGENT_STARTS_FOR_EACH,
                )),
                cx,
            ))
            .child(card(folders, cx))
            .into_any_element()
    }
}
