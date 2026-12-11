//! Sidebar VIEWS section: saved views (workspace, team, personal) with active highlight, an
//! unsaved-changes dot and a right-click menu.
//!
//! Owns: `render_views_section`. Data: `saved_views_for_sidebar`, `view_has_unsaved`
//! (`app/actions/views.rs`); menu: `entity_menu.rs`. Open state: `NavState::collapsed` (`views`).
//! Entry points: called from `sidebar`; renders nothing when there are no saved views.
use super::nav_item::fold_rows;
use super::*;
use crate::i18n;
use gpui::MouseDownEvent;

impl Tracklet {
    /// Section label and one row per saved view (workspace first, then team, then personal).
    pub(crate) fn render_views_section(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let views = self.views_in_order();
        if views.is_empty() {
            return vec![];
        }
        let header = self.render_section_label(i18n::t(i18n::MAC_SHELL_VIEWS), SECTION_VIEWS, cx);
        let mut rows = vec![];
        let t = theme(cx);
        let unsaved = self.view_has_unsaved();
        let spot = self.active_spot();
        for v in views {
            let id = v.id;
            let active = spot == Some(NavSpot::SavedView(id));
            let showing = self.view == View::Saved(id);
            let starred = self.nav.favorites.contains(FavKind::View, id);
            let row = self
                .nav_row_base(
                    "nav-saved-view",
                    "layers",
                    v.name.clone(),
                    active,
                    0.,
                    None,
                    true,
                    id.to_string(),
                    cx,
                    Some(View::Saved(id)),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                        this.open_entity_menu(
                            EntityTarget::View(id),
                            (f32::from(e.position.x), f32::from(e.position.y)),
                            cx,
                        )
                    }),
                )
                .when(showing && unsaved, |d| {
                    d.child(
                        div()
                            .id("view-unsaved-dot")
                            .size(px(6.))
                            .flex_none()
                            .rounded_full()
                            .bg(t.colors.accent)
                            .tooltip_with_shortcut(i18n::t(i18n::MAC_SHELL_UNSAVED_CHANGES), None),
                    )
                })
                .when(starred, |d| d.child(icon("star", 12., t.colors.warn)))
                .when(v.scope != ViewScope::Personal, |d| {
                    d.child(
                        div()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_meta)
                            .child(v.scope.label()),
                    )
                });
            rows.push(row.into_any_element());
        }
        let open = self.nav.is_open(SECTION_VIEWS);
        vec![header, fold_rows("saved-view-rows", open, rows)]
    }
}
