//! Rows of the views page: scope groups, and one row per view with its filters, layout, star and
//! actions menu.
//! Owns: `render_view_groups`.
//! Entry points: called from `render_views_page`.
use super::*;
use crate::i18n;
use gpui::MouseDownEvent;
use ui::HoverRowExt as _;

impl Tracklet {
    /// The scrolling list, one group per scope (in the order of `views_in_order`).
    pub(super) fn render_view_groups(
        &mut self,
        views: Vec<SidebarView>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let mut out: Vec<AnyElement> = vec![];
        for scope in [ViewScope::Workspace, ViewScope::Team, ViewScope::Personal] {
            let group: Vec<&SidebarView> = views.iter().filter(|v| v.scope == scope).collect();
            if group.is_empty() {
                continue;
            }
            out.push(
                div()
                    .h(px(38.))
                    .flex_none()
                    .px(px(24.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .relative()
                    .child(ui::row_band(cx).bg(t.colors.group_header))
                    .text_size(t.text.small)
                    .font_weight(FontWeight(500.))
                    .text_color(t.colors.text)
                    .child(scope.label())
                    .child(
                        div()
                            .font_weight(FontWeight(400.))
                            .text_color(t.colors.text_tertiary)
                            .child(group.len().to_string()),
                    )
                    .into_any_element(),
            );
            for v in group {
                out.push(self.render_view_row(v, cx));
            }
        }
        div()
            .id("views-list")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .children(out)
            .with_scrollbar()
            .into_any_element()
    }

    fn render_view_row(&mut self, v: &SidebarView, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let id = v.id;
        // Element ids carry the view, so every row's buttons stay distinct.
        let key = |part: &str| gpui::SharedString::from(format!("{part}:{id}"));
        let stored = self.lookup.views.iter().find(|x| x.0 == id);
        let json = stored.map_or("", |x| x.2.as_str());
        let summary = Filter::from_json(json).describe(&self.lookup).join("  ·  ");
        let board = view_display(json).is_some_and(|d| d.board);
        let team = self
            .view_team(id)
            .and_then(|t| self.lookup.team(t))
            .map(|t| t.name.clone());
        let starred = self.nav.favorites.contains(FavKind::View, id);
        let button = |part: &str, glyph: &'static str, tint: Hsla| {
            let name = key(part);
            div()
                .id(name.clone())
                .pressable(glyph)
                .size(px(28.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .hover_bg(t.colors.control_active, t.radii.pill)
                .when(ui::probes_enabled(), |d| {
                    d.child(ui::probe(name.to_string()))
                })
                .child(icon(glyph, 14., tint))
        };
        let star = button(
            "view-star",
            "star",
            if starred {
                t.colors.warn
            } else {
                t.colors.text_tertiary
            },
        )
        .tooltip_with_shortcut(
            if starred {
                i18n::t(i18n::MAC_LISTS_REMOVE_FROM_FAVORITES)
            } else {
                i18n::t(i18n::MAC_LISTS_ADD_TO_FAVORITES)
            },
            None,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            cx.stop_propagation();
            this.toggle_favorite(FavKind::View, id, cx)
        }));
        let more = button("view-more", "ellipsis", t.colors.text_secondary)
            .tooltip_with_shortcut(i18n::t(i18n::MAC_LISTS_RENAME_DUPLICATE_DELETE), None)
            .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                cx.stop_propagation();
                let at = e.position();
                this.open_entity_menu(
                    EntityTarget::View(id),
                    (f32::from(at.x), f32::from(at.y)),
                    cx,
                )
            }));
        div()
            .id(key("view-row"))
            .pressable(v.name.clone())
            .h(px(44.))
            .flex_none()
            .pl(px(24.))
            .pr(px(16.))
            .flex()
            .items_center()
            .gap(px(12.))
            .cursor_pointer()
            .hover_row(cx)
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe(format!("view-row:{id}")))
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.set_view(View::Saved(id), window, cx)
            }))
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
            .child(icon(
                if board { "layout-grid" } else { "layers" },
                16.,
                t.colors.text_meta,
            ))
            .child(
                div()
                    .w(px(260.))
                    .flex_shrink_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(t.text.body)
                    .font_weight(FontWeight(500.))
                    .text_color(t.colors.text)
                    .child(v.name.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .child(if summary.is_empty() {
                        i18n::t(i18n::MAC_LISTS_NO_FILTERS).to_string()
                    } else {
                        summary
                    }),
            )
            .children(team.map(|name| {
                div()
                    .flex_none()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_meta)
                    .child(name)
            }))
            .child(star)
            .child(more)
            .into_any_element()
    }
}
