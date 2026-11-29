//! A team folder in the sidebar: header row with caret (click collapses) and its Issues / Cycles /
//! Projects / Views rows.
//!
//! Owns: `render_team_folder`. Open state is `NavState::collapsed` (`team:<id>`), persisted.
//! Entry points: called from `sidebar` for every team, sub-teams after their parent.
use super::SIDE_X;
use super::active::team_key;
use super::nav_item::fold_rows;
use super::*;
use crate::data::TeamInfo;
use crate::screens::shared::team_badge::team_badge;

impl Tracklet {
    /// Header and (when open) children of one team.
    pub(crate) fn render_team_folder(
        &mut self,
        team: &TeamInfo,
        depth: usize,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let (tid, name) = (team.id, team.name.as_str());
        // A sub-team is set in under its parent, with its rows.
        let indent = 14. * depth as f32;
        let t = theme(cx);
        let key = team_key(tid);
        let open = self.nav.is_open(&key);
        let spot = self.active_spot();
        let here = spot == Some(NavSpot::TeamFolder(tid));
        let toggle_key = key.clone();
        let header = div()
            .id(("team-folder", tid.as_u128() as usize))
            .pressable_toggled(name.to_string(), open)
            .mx(px(SIDE_X))
            .pl(px(6. + indent))
            .h(px(metrics::SIDEBAR_ITEM_H))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(t.radii.md)
            .cursor_pointer()
            .text_size(t.text.body)
            .text_color(t.colors.nav_text)
            .when(here, |d| d.bg(t.colors.sidebar_active))
            .when(!here, |d| d.hover_bg(t.colors.row_hover, t.radii.md))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.toggle_nav_section(&toggle_key, cx)
            }))
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe(format!("nav-team-folder:{tid}")))
            })
            .child(team_badge(team, 16., cx))
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(name.to_string()),
            )
            .child(ui::sidebar_caret(
                ("team-caret", tid.as_u128() as usize),
                open,
                10.,
                t.colors.nav_text,
            ))
            .into_any_element();
        let mut rows = vec![];
        if self.lookup.triage_on(tid) {
            let now = display_now_ms();
            let waiting = self
                .lookup
                .triage
                .keys()
                .filter(|i| self.lookup.in_queue(tid, **i, now, false))
                .count();
            let label = match waiting {
                0 => "Triage".to_string(),
                n => format!("Triage  {n}"),
            };
            let row = self.nav_row_base(
                "nav-team-triage",
                "inbox",
                label,
                spot == Some(NavSpot::TeamTriage(tid)),
                14. + indent,
                None,
                true,
                tid.to_string(),
                cx,
                Some(View::Triage(tid)),
            );
            rows.push(row.into_any_element());
        }
        for (id, ic, label, own, target) in [
            (
                "nav-team",
                "copy",
                "Issues",
                NavSpot::TeamIssues(tid),
                self.team_issues_view(tid),
            ),
            (
                "nav-team-cycles",
                "refresh-cw",
                "Cycles",
                NavSpot::TeamCycles(tid),
                View::TeamCycles(tid),
            ),
            (
                "nav-team-projects",
                "box",
                "Projects",
                NavSpot::TeamProjects(tid),
                View::TeamProjects(tid),
            ),
            (
                "nav-team-views",
                "layers",
                "Views",
                NavSpot::TeamViews(tid),
                View::TeamViews(tid),
            ),
            (
                "nav-team-documents",
                "file-text",
                "Documents",
                NavSpot::TeamDocuments(tid),
                View::Documents(Some(tid)),
            ),
        ] {
            // The id carries the team: every team has the same rows.
            let row = self.nav_row_base(
                id,
                ic,
                label.into(),
                spot == Some(own),
                14. + indent,
                None,
                true,
                tid.to_string(),
                cx,
                Some(target),
            );
            rows.push(row.into_any_element());
        }
        let folder = fold_rows(("team-rows", tid.as_u128() as usize), open, rows);
        vec![header, folder]
    }
}
