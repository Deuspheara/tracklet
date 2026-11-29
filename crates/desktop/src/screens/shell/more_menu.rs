//! The "More" row of the sidebar and its menu: the workspace pages without a row of their own.
//!
//! Owns: `render_more_row`. State: `NavState::more_menu`.
//! Entry points: called from `render_sidebar`.
use super::*;

/// Bounds key of the row the menu hangs from.
const MORE: &str = "nav-more";
/// Menu panel width (px).
const MENU_W: f32 = 220.;

/// Where a menu entry leads.
#[derive(Clone, Copy)]
enum Dest {
    Cycles,
    Pulse,
    Dashboards,
    Search,
    Page(SettingsPage),
    Shortcuts,
}

impl Tracklet {
    /// The row; its menu floats beside it while open.
    pub(super) fn render_more_row(&mut self, active: bool, cx: &mut Context<Self>) -> AnyElement {
        let row = self
            .nav_row_base(
                MORE,
                "ellipsis",
                "More".into(),
                active,
                0.,
                None,
                true,
                String::new(),
                cx,
                None,
            )
            .cursor_pointer()
            .child(ui::trigger_bounds(MORE))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.nav.more_menu = !this.nav.more_menu;
                cx.notify();
            }));
        div()
            .flex()
            .flex_col()
            .flex_none()
            .child(row)
            .children(self.render_more_menu(cx))
            .into_any_element()
    }

    fn render_more_menu(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.nav.more_menu {
            return None;
        }
        let anchor = shared::popover::trigger(cx, MORE)?;
        let t = theme(cx);
        let entries = [
            ("more-cycles", "refresh-cw", "All cycles", Dest::Cycles),
            ("more-pulse", "bell", "Pulse", Dest::Pulse),
            (
                "more-dashboards",
                "chart-column",
                "Dashboards",
                Dest::Dashboards,
            ),
            ("more-search", "search", "Search", Dest::Search),
            (
                "more-labels",
                "label-oval",
                "Labels",
                Dest::Page(SettingsPage::Labels),
            ),
            (
                "more-teams",
                "users",
                "Teams",
                Dest::Page(SettingsPage::Teams),
            ),
            (
                "more-settings",
                "settings",
                "Settings",
                Dest::Page(SettingsPage::Preferences),
            ),
            (
                "more-shortcuts",
                "circle-help",
                "Keyboard shortcuts",
                Dest::Shortcuts,
            ),
        ];
        let items: Vec<ui::NavItem> = entries
            .into_iter()
            .map(|(id, glyph, label, dest)| {
                let on = match dest {
                    Dest::Cycles => self.view == View::Cycles,
                    Dest::Pulse => self.view == View::Pulse,
                    Dest::Dashboards => {
                        matches!(self.view, View::Dashboards | View::Dashboard(_))
                    }
                    _ => false,
                };
                let row = ui::menu_row(id, false, cx)
                    .child(icon(glyph, 14., t.colors.text_tertiary))
                    .child(div().flex_1().child(label))
                    .when(on, |d| d.child(icon("check", 14., t.colors.text_secondary)))
                    .when(ui::probes_enabled(), |d| d.child(ui::probe(id.to_string())));
                let run = shared::popover::dismiss_with(cx, move |this, window, cx| {
                    this.nav.more_menu = false;
                    match dest {
                        Dest::Cycles => this.set_view(View::Cycles, window, cx),
                        Dest::Pulse => this.set_view(View::Pulse, window, cx),
                        Dest::Dashboards => this.set_view(View::Dashboards, window, cx),
                        Dest::Search => this.open_search(window, cx),
                        Dest::Page(p) => this.open_settings_page(p, window, cx),
                        Dest::Shortcuts => this.open_help(HelpPage::Shortcuts, window, cx),
                    }
                    cx.notify();
                });
                ui::NavItem::new(row, run).current(on).label(label)
            })
            .collect();
        Some(
            ui::nav_menu("more-menu", "More", anchor, popover_shell(MENU_W, cx))
                .items(items)
                .on_close(shared::popover::dismiss_with(cx, |this, _, cx| {
                    this.nav.more_menu = false;
                    cx.notify();
                }))
                .into_any_element(),
        )
    }
}
