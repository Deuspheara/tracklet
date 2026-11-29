//! The "Coding agents" part of Preferences: which tools, their standing instructions and each
//! team's repository folder, all kept on this computer.
//!
//! Owns: `render_agent_preferences`. Entry points: the preferences page.
//! Depends on: `app/actions/agent.rs` (folder choice).
use super::*;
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
                let desc = format!(
                    "Offered on issues; runs the {} command in the terminal",
                    tool.command()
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
                    .map_or("Asked the first time", String::as_str)
                    .to_string();
                let choose = button(
                    eid("agent-folder", id),
                    "Choose folder",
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
                "Coding agents",
                Some("Start an agent on an issue with \u{2318}\u{2325}. or the button beside its identifier."),
                cx,
            ))
            .child(card(tools, cx))
            .child(section_head(
                "Standing instructions",
                Some("Added to every prompt."),
                cx,
            ))
            .child(notes)
            .child(section_head(
                "Repository folders",
                Some("Where the agent starts, for each team."),
                cx,
            ))
            .child(card(folders, cx))
            .into_any_element()
    }
}
