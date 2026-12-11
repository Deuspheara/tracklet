//! Palette entries made from the workspace: pages, initiatives, imports and exports.
//! Owns: `impl Tracklet` methods for this concern. Entry points: page_palette_items.
use crate::app::{
    ExportScope, GoKind, InitiativeCmd, PaletteCmd, PaletteItem, PickerKind, Tracklet,
};
use crate::data::View;
use crate::i18n;

impl Tracklet {
    /// One entry per team page, project, saved view and cycle, plus the "open …" dropdowns.
    pub(crate) fn page_palette_items(&self, act: &mut impl FnMut(&str, &str, PaletteCmd)) {
        let l = &self.lookup;
        for (label, hint, kind) in [
            (
                i18n::t(i18n::MAC_SHELL_OPEN_PROJECT2),
                "O P",
                GoKind::Project,
            ),
            (i18n::t(i18n::MAC_SHELL_OPEN_CYCLE), "O C", GoKind::Cycle),
            (i18n::t(i18n::MAC_SHELL_OPEN_VIEW2), "O V", GoKind::View),
            (
                i18n::t(i18n::MAC_SHELL_OPEN_INITIATIVE),
                "O I",
                GoKind::Initiative,
            ),
        ] {
            act(label, hint, PaletteCmd::Pick(PickerKind::GoTo(kind)));
        }
        for team in &l.teams {
            for (page, view) in [
                (i18n::MAC_SHELL_GO_TO_ISSUES, View::Team(team.id)),
                (i18n::MAC_SHELL_GO_TO_BOARD, View::Board(team.id)),
                (i18n::MAC_SHELL_GO_TO_PROJECTS, View::TeamProjects(team.id)),
                (i18n::MAC_SHELL_GO_TO_CYCLES, View::TeamCycles(team.id)),
                (i18n::MAC_SHELL_GO_TO_VIEWS, View::TeamViews(team.id)),
                (i18n::MAC_SHELL_GO_TO_ARCHIVE, View::Archive(team.id)),
            ] {
                act(
                    &i18n::fill(i18n::t(page), "team", &team.name),
                    "",
                    PaletteCmd::Goto(view),
                );
            }
            if l.triage_on(team.id) {
                let label = i18n::fill(i18n::t(i18n::MAC_SHELL_GO_TO_TRIAGE), "team", &team.name);
                act(&label, "", PaletteCmd::Goto(View::Triage(team.id)));
            }
        }
        for i in &l.initiatives {
            act(
                &i18n::fill(i18n::t(i18n::MAC_SHELL_INITIATIVE_NAMED), "name", &i.name),
                "",
                PaletteCmd::Goto(View::Initiative(i.id)),
            );
        }
        for p in &l.projects {
            act(
                &i18n::fill(i18n::t(i18n::MAC_SHELL_PROJECT_NAMED), "name", &p.name),
                "",
                PaletteCmd::Goto(View::Project(p.id)),
            );
        }
        for (id, name, _) in &l.views {
            act(
                &i18n::fill(i18n::t(i18n::MAC_SHELL_VIEW_NAMED), "name", name),
                "",
                PaletteCmd::Goto(View::Saved(*id)),
            );
        }
        for c in l.listed_cycles() {
            let team = l
                .team(c.team)
                .map_or(i18n::t(i18n::MAC_SHELL_TEAM), |t| t.name.as_str());
            act(
                &i18n::fill(
                    &i18n::fill(i18n::t(i18n::MAC_SHELL_CYCLE_NAMED), "team", team),
                    "name",
                    &c.name,
                ),
                "",
                PaletteCmd::Goto(View::Cycle(c.id)),
            );
        }
    }
    /// What can be done to the initiative (or the project's initiatives) on screen.
    pub(super) fn initiative_palette_items(&self) -> Vec<PaletteItem> {
        use InitiativeCmd as C;
        let cmds: Vec<(&str, C)> = match self.view {
            View::Initiative(id) => match self.initiative(id) {
                Some(i) if i.deleted => {
                    vec![(i18n::t(i18n::MAC_SHELL_RESTORE_INITIATIVE), C::Restore(id))]
                }
                Some(_) => vec![
                    (
                        i18n::t(i18n::MAC_SHELL_ADD_OR_REMOVE_INITIATIVE_PROJECTS),
                        C::Projects(id),
                    ),
                    (
                        i18n::t(i18n::MAC_SHELL_CHANGE_INITIATIVE_STATUS),
                        C::ChangeStatus(id),
                    ),
                    (
                        i18n::t(i18n::MAC_SHELL_SET_INITIATIVE_OWNER),
                        C::SetOwner(id),
                    ),
                    (
                        i18n::t(i18n::MAC_SHELL_SET_INITIATIVE_PRIORITY),
                        C::SetPriority(id),
                    ),
                    (
                        i18n::t(i18n::MAC_SHELL_SET_INITIATIVE_LABELS),
                        C::SetLabels(id),
                    ),
                    (
                        i18n::t(i18n::MAC_SHELL_SET_PARENT_INITIATIVE),
                        C::SetParent(id),
                    ),
                    (
                        i18n::t(i18n::MAC_SHELL_ADD_OR_REMOVE_SUB_INITIATIVES),
                        C::Subs(id),
                    ),
                    (
                        i18n::t(i18n::MAC_SHELL_POST_INITIATIVE_UPDATE),
                        C::PostUpdate(id),
                    ),
                    (i18n::t(i18n::MAC_SHELL_EDIT_INITIATIVE), C::Edit(id)),
                    (i18n::t(i18n::MAC_SHELL_DELETE_INITIATIVE), C::Delete(id)),
                ],
                None => vec![],
            },
            View::Project(id) => vec![(i18n::t(i18n::MAC_SHELL_SET_INITIATIVE), C::OfProject(id))],
            _ => vec![],
        };
        cmds.into_iter()
            .map(|(label, c)| PaletteItem {
                label: label.into(),
                hint: String::new(),
                cmd: PaletteCmd::Initiative(c),
            })
            .collect()
    }
    /// CSV export of what is in front of the user, and import.
    pub(super) fn transfer_palette_items(&self, act: &mut impl FnMut(&str, &str, PaletteCmd)) {
        if self.lists_issues() {
            let cmd = PaletteCmd::Export(ExportScope::View);
            act(i18n::t(i18n::MAC_SHELL_EXPORT_THIS_VIEW_AS_CSV), "", cmd);
        }
        if !self.targets().is_empty() {
            let cmd = PaletteCmd::Export(ExportScope::Selection);
            act(
                i18n::t(i18n::MAC_SHELL_EXPORT_SELECTED_ISSUES_AS_CSV),
                "",
                cmd,
            );
        }
        if let Some(team) = self.current_team().and_then(|t| self.lookup.team(t)) {
            let cmd = PaletteCmd::Export(ExportScope::Team(team.id));
            act(
                &i18n::fill(i18n::t(i18n::MAC_SHELL_EXPORT_TEAM), "team", &team.name),
                "",
                cmd,
            );
        }
        act(
            i18n::t(i18n::MAC_SHELL_IMPORT_ISSUES_FROM_CSV),
            "",
            PaletteCmd::Import,
        );
    }
}
