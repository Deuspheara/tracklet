//! The tabs of the window, in the title bar once a second tab or a pinned one is there.
//!
//! Owns: `render_tab_strip`.
//! States of a tab: showing, hover (pin and close appear), pinned (an icon alone until it shows,
//! then its title and the pin that lets go of it).
//! Depends on: `app/actions/tabs.rs`.
use super::*;
use crate::i18n;
use gpui::SharedString;

/// Height of a tab and the widest it grows (px).
const TAB_H: f32 = 28.;
const TAB_W: f32 = 190.;

impl Tracklet {
    /// Where the tab at `i` is: the one showing may be ahead of its history.
    fn tab_route(&self, i: usize) -> Route {
        if i == self.nav.tabs.active() {
            self.current_route()
        } else {
            self.nav.tabs.route(i, &self.nav.history).clone()
        }
    }

    /// What the tab on `route` is called.
    pub(crate) fn tab_title(&mut self, i: usize) -> String {
        let r = self.tab_route(i);
        if let Some(issue) = r.detail
            && let Some(name) = self.issue_tab_title(issue)
        {
            return name;
        }
        // The title is read as for the page showing.
        let showing = std::mem::replace(&mut self.view, r.view);
        let title = self.view_title();
        self.view = showing;
        title
    }

    fn issue_tab_title(&self, issue: Uuid) -> Option<String> {
        self.sync.read(|c| {
            let r = c.pool.get(ModelKind::Issue, issue)?;
            let team = r.id_field("team_id").and_then(|t| self.lookup.team(t))?;
            Some(format!(
                "{}-{} {}",
                team.key,
                r.int("number"),
                r.str("title")
            ))
        })
    }

    /// The mark of the tab at `i`: the status of its issue, else the sign of its page.
    fn tab_mark(&self, i: usize, cx: &App) -> AnyElement {
        let c = theme(cx).colors;
        let r = self.tab_route(i);
        let state = r.detail.and_then(|issue| {
            let id = self.sync.read(|c| {
                c.pool
                    .get(ModelKind::Issue, issue)
                    .and_then(|r| r.id_field("state_id"))
            })?;
            self.lookup.states.get(&id)
        });
        if let Some(state) = state {
            return ui::status_icon(state.kind, state.color, metrics::NAV_ICON);
        }
        let name = match &r.view {
            View::Inbox | View::Triage(_) => "inbox",
            View::MyIssues => "focus",
            View::Team(_) => "copy",
            View::Board(_) => "layout-grid",
            View::Projects | View::TeamProjects(_) | View::Project(_) => "box",
            View::Initiatives | View::Initiative(_) => "target",
            View::Cycles | View::TeamCycles(_) | View::Cycle(_) => "refresh-cw",
            View::Views | View::TeamViews(_) | View::Saved(_) => "layers",
            View::Documents(_) | View::Document(_) => "file-text",
            View::Drafts => "square-pen",
            View::Agent(_) => "bot",
            View::Search => "search",
            View::Settings(_) => "settings",
            View::Archive(_) => "archive",
            View::Pulse => "zap",
            View::Dashboards | View::Dashboard(_) => "chart-column",
            View::Gallery => "layout-grid",
        };
        let tint = match &r.view {
            View::Project(id) => self
                .lookup
                .projects
                .iter()
                .find(|p| p.id == *id)
                .map(|p| p.color),
            _ => None,
        };
        icon(name, metrics::NAV_ICON, tint.unwrap_or(c.nav_text)).into_any_element()
    }

    pub(crate) fn render_tab_strip(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.nav.tabs.shown() {
            return None;
        }
        let t = theme(cx);
        let active = self.nav.tabs.active();
        let tabs: Vec<(u64, bool)> = self
            .nav
            .tabs
            .list()
            .iter()
            .map(|t| (t.id, t.pinned))
            .collect();
        let alone = tabs.len() < 2;
        let mut strip = ui::window_drag_blocker(div().id("tab-strip"))
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(4.))
            .overflow_hidden();
        for (i, (id, pinned)) in tabs.into_iter().enumerate() {
            let on = i == active;
            // A pinned tab that is not showing keeps to its mark.
            let compact = pinned && !on;
            let title = self.tab_title(i);
            let mark = self.tab_mark(i, cx);
            let group = SharedString::from(format!("tab-{id}"));
            let pin = (!compact).then(|| {
                self.tab_button(
                    format!("tab-pin-{i}"),
                    "pin",
                    if pinned {
                        i18n::t(i18n::MAC_SHELL_UNPIN_TAB)
                    } else {
                        i18n::t(i18n::MAC_SHELL_PIN_TAB)
                    },
                    cx,
                )
                .when(!pinned, |d| {
                    d.opacity(0.).group_hover(group.clone(), |s| s.opacity(1.))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.toggle_tab_pin(Some(i), cx)
                }))
            });
            let close = (!pinned && !alone).then(|| {
                self.tab_button(
                    format!("tab-close-{i}"),
                    "x",
                    i18n::t(i18n::MAC_SHELL_CLOSE_TAB),
                    cx,
                )
                .opacity(if on { 1. } else { 0. })
                .group_hover(group.clone(), |s| s.opacity(1.))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.close_tab(Some(i), window, cx)
                }))
            });
            let key = format!("tab-{i}");
            strip = strip.child(
                div()
                    .id(("tab", id as usize))
                    .pressable_selected(title.clone(), on)
                    .group(group)
                    .relative()
                    .when(ui::probes_enabled(), |d| d.child(ui::probe(key)))
                    .h(px(TAB_H))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .map(|d| {
                        if compact {
                            d.w(px(TAB_H + 4.)).flex_none().justify_center()
                        } else {
                            d.max_w(px(TAB_W)).min_w(px(72.)).pl(px(10.)).pr(px(4.))
                        }
                    })
                    .rounded(t.radii.lg)
                    .cursor_pointer()
                    .text_size(t.text.small)
                    .text_color(if on { t.colors.text } else { t.colors.nav_text })
                    .when(on, |d| d.bg(t.colors.sidebar_active))
                    .when(!on, |d| d.hover_bg(t.colors.row_hover, t.radii.lg))
                    .when(compact, |d| d.tooltip_with_shortcut(title.clone(), None))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.select_tab(i, window, cx)
                    }))
                    .child(div().flex_none().child(mark))
                    .when(!compact, |d| {
                        d.child(div().flex_1().min_w_0().truncate().child(title))
                    })
                    .children(pin)
                    .children(close),
            );
        }
        let add = self
            .tab_button(
                "tab-new".to_string(),
                "plus",
                i18n::t(i18n::MAC_SHELL_NEW_TAB),
                cx,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.new_tab(window, cx)));
        Some(strip.child(add).into_any_element())
    }

    /// A small icon button of the strip.
    fn tab_button(
        &self,
        key: String,
        glyph: &'static str,
        label: &'static str,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let t = theme(cx);
        div()
            .id(SharedString::from(key.clone()))
            .pressable(label)
            .relative()
            .when(ui::probes_enabled(), |d| d.child(ui::probe(key)))
            .size(px(20.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .hover_bg(t.colors.control_active, t.radii.pill)
            .child(icon(glyph, 12., t.colors.text_tertiary))
    }
}
