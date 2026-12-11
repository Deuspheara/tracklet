//! The location bar at the top of the page, the same on every page: clickable breadcrumbs (the
//! page name of a project / cycle / view opens the switcher) behind the page's glyph, previous /
//! next, star and the page's own menu on the left; the page's actions on the right
//! (`page_actions`).
//!
//! Owns: `render_nav_bar`, `follow_crumb`, and the 24 px bar button (`nav_button`: disabled ones
//! are dimmed and have no handler) the title bar uses too.
//! Entry points: called from the root view for every screen.
//! Depends on: `shared::titles` (breadcrumbs), `app/actions/{navigation,favorites}`.
use super::*;
use crate::i18n;
use crate::screens::shared::titles::{Crumb, CrumbGo};

/// The widest a crumb on the way to an issue gets.
const CRUMB_W: f32 = 150.;

impl Tracklet {
    /// 24 px ghost icon button; `enabled == false` dims it and removes the pointer affordance.
    pub(super) fn nav_button(
        &self,
        id: &'static str,
        name: &'static str,
        enabled: bool,
        on: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let t = theme(cx);
        div()
            .id(id)
            .pressable(name)
            .size(px(24.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .when(on, |d| d.bg(t.colors.control_active))
            .when(enabled, |d| {
                d.cursor_pointer().relative().child(hover_fade(HoverFade {
                    hover: t.colors.row_hover,
                    pressed: None,
                    radius: px(12.),
                }))
            })
            .child(icon(
                name,
                16.,
                if enabled {
                    t.colors.text_secondary
                } else {
                    t.colors.text_meta.opacity(0.4)
                },
            ))
            .when(ui::probes_enabled(), |d| d.child(ui::probe(id.to_string())))
    }

    fn render_crumb(&self, i: usize, c: &Crumb, last: bool, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let go = c.go.clone();
        let clickable = go != CrumbGo::Here;
        let switch = matches!(go, CrumbGo::Switch(_));
        let open = switch
            && self
                .picker
                .as_ref()
                .is_some_and(|p| matches!(p.kind, PickerKind::GoTo(_)));
        div()
            .id(("crumb", i))
            .pressable(c.label.clone())
            .h(px(24.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(4.))
            .min_w_0()
            // Beside an issue's long title the way there keeps its words; the title gives way.
            .map(|d| {
                if self.detail.is_some() && !last {
                    d.flex_none().max_w(px(CRUMB_W))
                } else {
                    d.flex_shrink_1()
                }
            })
            .rounded_full()
            .text_size(t.text.body)
            .when(last, |d| {
                d.text_color(t.colors.text).font_weight(FontWeight(500.))
            })
            .when(!last, |d| d.text_color(t.colors.text_secondary))
            .when(open, |d| d.bg(t.colors.row_hover))
            .when(switch, |d| d.child(ui::trigger_bounds(SWITCH_CRUMB)))
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe(format!("crumb-{i}")))
            })
            .when_some(self.crumb_name(c), |d, name| {
                d.child(ui::trigger_bounds(name))
            })
            .when(clickable, |d| {
                d.cursor_pointer()
                    .hover(|s| s.text_color(t.colors.text))
                    .hover_bg(t.colors.row_hover, px(12.))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.follow_crumb(&go, window, cx)
                    }))
            })
            .child(ui::truncate_with_tooltip(
                ("crumb-label", i),
                c.label.clone(),
                t.text.body,
            ))
            .when(switch, |d| {
                d.child(
                    div()
                        .flex_none()
                        .child(icon("chevron-down", 12., t.colors.text_meta)),
                )
            })
            .into_any_element()
    }

    /// Navigate where a breadcrumb segment points.
    pub(crate) fn follow_crumb(
        &mut self,
        go: &CrumbGo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match go {
            CrumbGo::Here => {}
            CrumbGo::View(v) => self.set_view(v.clone(), window, cx),
            CrumbGo::CloseDetail => self.close_detail(window, cx),
            CrumbGo::Switch(kind) => self.open_switcher(*kind, window, cx),
            CrumbGo::TeamsList => {
                self.settings.team_sel = None;
                cx.notify();
            }
        }
    }

    /// Previous / next buttons beside the name of a project, cycle or saved view.
    fn render_sibling_buttons(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let kind = self.switch_target().filter(|_| self.detail.is_none())?;
        let (prev, next) = match kind {
            GoKind::Project => (
                i18n::t(i18n::MAC_SHELL_PREVIOUS_PROJECT),
                i18n::t(i18n::MAC_SHELL_NEXT_PROJECT),
            ),
            GoKind::Cycle => (
                i18n::t(i18n::MAC_SHELL_PREVIOUS_CYCLE),
                i18n::t(i18n::MAC_SHELL_NEXT_CYCLE),
            ),
            GoKind::View => (
                i18n::t(i18n::MAC_SHELL_PREVIOUS_VIEW),
                i18n::t(i18n::MAC_SHELL_NEXT_VIEW),
            ),
            GoKind::Initiative => (
                i18n::t(i18n::MAC_SHELL_PREVIOUS_INITIATIVE),
                i18n::t(i18n::MAC_SHELL_NEXT_INITIATIVE),
            ),
        };
        let more = self.switch_siblings(kind).len() > 1;
        let mut row = div().flex().flex_none().items_center().ml(px(4.));
        for (id, glyph, tip, keys, delta) in [
            ("nav-prev-sibling", "chevron-up", prev, "⌥↑", -1),
            ("nav-next-sibling", "chevron-down", next, "⌥↓", 1),
        ] {
            row = row.child(
                self.nav_button(id, glyph, more, false, cx)
                    .tooltip_with_shortcut(tip, Some(keys))
                    .when(more, |d| {
                        d.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.step_sibling(delta, window, cx)
                        }))
                    }),
            );
        }
        Some(row.into_any_element())
    }

    /// What a crumb of the open issue stands for, where something looks for it by that name.
    fn crumb_name(&self, c: &Crumb) -> Option<&'static str> {
        self.detail.as_ref()?;
        match c.go {
            CrumbGo::CloseDetail => Some("close-detail"),
            CrumbGo::View(View::Project(_)) => Some("detail-project-crumb"),
            _ => None,
        }
    }

    /// The glyph in front of the page's own name.
    fn page_glyph(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.detail.is_some() {
            return None;
        }
        let t = theme(cx);
        let plain = |name: &str| Some(icon(name, 14., t.colors.text_tertiary).into_any_element());
        match self.view {
            View::Project(id) => self
                .project_rows_in(true)
                .into_iter()
                .find(|p| p.id == id)
                .map(|p| self.project_glyph(p.icon, p.color, 14.)),
            View::Initiative(id) => self
                .initiative(id)
                .map(|i| self.initiative_glyph(i.color, 14.)),
            View::Cycle(_) => plain("refresh-cw"),
            View::Document(_) => plain("file-text"),
            _ => None,
        }
    }

    /// The bar. Shown on every screen.
    pub(crate) fn render_nav_bar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let mut crumbs = self.breadcrumbs();
        // An open issue is named by its key and its title.
        if let Some(id) = self.detail.as_ref().map(|d| d.id)
            && let Some(last) = crumbs.last_mut()
        {
            let title = self.sync.read(|c| {
                c.pool
                    .get(ModelKind::Issue, id)
                    .map(|r| r.str("title").to_string())
            });
            if let Some(title) = title.filter(|t| !t.is_empty()) {
                last.label = format!("{}  {title}", last.label);
            }
        }
        let n = crumbs.len();
        let mut glyph = self.page_glyph(cx);
        let mut bar = div()
            .id("nav-bar")
            .h(px(metrics::BAR_H))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(2.))
            .pl(px(metrics::BAR_PAD + 4.))
            .pr(px(metrics::BAR_PAD))
            .border_b_1()
            .border_color(t.colors.border_subtle);
        for (i, c) in crumbs.iter().enumerate() {
            if i > 0 {
                bar = bar.child(icon("chevron-right", 12., t.colors.text_meta.opacity(0.7)));
            }
            if i + 1 == n
                && let Some(g) = glyph.take()
            {
                bar = bar.child(div().flex_none().ml(px(6.)).child(g));
            }
            bar = bar.child(self.render_crumb(i, c, i + 1 == n, cx));
        }
        bar = bar.children(self.render_sibling_buttons(cx));
        if let Some((kind, id)) = self.favorite_target() {
            let on = self.nav.favorites.contains(kind, id);
            bar = bar.child(
                div()
                    .id("favorite-toggle")
                    .pressable_toggled(i18n::t(i18n::MAC_SHELL_FAVORITE), on)
                    .size(px(24.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .cursor_pointer()
                    .hover_bg(t.colors.row_hover, px(12.))
                    .tooltip_with_shortcut(
                        if on {
                            i18n::t(i18n::MAC_SHELL_REMOVE_FROM_FAVORITES)
                        } else {
                            i18n::t(i18n::MAC_SHELL_ADD_TO_FAVORITES)
                        },
                        None,
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.toggle_favorite(kind, id, cx)
                    }))
                    .child(icon(
                        "star",
                        14.,
                        if on {
                            t.colors.warn
                        } else {
                            t.colors.text_tertiary
                        },
                    ))
                    .when(ui::probes_enabled(), |d| {
                        d.child(ui::probe("favorite-toggle".to_string()))
                    }),
            );
        }
        bar.children(self.render_page_lead(cx))
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(6.))
                    .children(self.render_page_actions(cx)),
            )
            .into_any_element()
    }
}
