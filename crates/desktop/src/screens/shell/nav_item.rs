//! Sidebar building blocks: nav rows, section labels and the small icon buttons. Rows rest in
//! `nav_text`, under the page; hover lifts them and the row showing takes `text`.
//!
//! Owns: `render_nav_link`, `nav_row_base`, `render_section_label`, `render_icon_button`,
//! `fold_rows` (the open / close slide of a section or folder).
//! Entry points: used by `sidebar`.
//! Depends on: `view::View` for navigation targets.
use super::SIDE_X;
use super::*;

impl Tracklet {
    /// A top-level nav row (no indent, no icon tint), with the unread badge of the inbox.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_nav_link(
        &self,
        id: &'static str,
        icon_name: &'static str,
        label: &'static str,
        active: bool,
        badge: Option<usize>,
        v: View,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let dot = id == "nav-inbox" && self.settings.prefs.inbox_badge_dot;
        self.nav_row_base(
            id,
            icon_name,
            label.into(),
            active,
            0.,
            None,
            true,
            String::new(),
            cx,
            Some(v),
        )
        .when(dot && badge.is_some_and(|b| b > 0), |d| {
            d.child(div().size(px(6.)).rounded_full().bg(t.colors.text_meta))
        })
        .when_some(badge.filter(|b| *b > 0 && !dot), |d, b| {
            d.child(
                div()
                    .h(px(18.))
                    .min_w(px(18.))
                    .px(px(4.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.))
                    .bg(t.colors.control)
                    .text_size(t.text.small)
                    .text_color(t.colors.text)
                    .child(b.to_string()),
            )
        })
        .into_any_element()
    }

    /// Row chrome shared by nav rows and favourites: hover/active states, icon, label.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn nav_row_base(
        &self,
        id: &'static str,
        icon_name: &str,
        label: String,
        active: bool,
        indent: f32,
        icon_color: Option<Hsla>,
        grow_label: bool,
        key: String,
        cx: &mut Context<Self>,
        v: Option<View>,
    ) -> gpui::Stateful<gpui::Div> {
        let t = theme(cx);
        let clickable = v.is_some();
        let element_id = gpui::SharedString::from(format!("{id}:{key}"));
        div()
            // Element ids must be unique, or clicks are lost: rows sharing `id` differ by `key`.
            .id(element_id)
            .pressable_selected(label.clone(), active)
            .h(px(metrics::SIDEBAR_ITEM_H))
            .mb(px(metrics::SIDEBAR_PITCH - metrics::SIDEBAR_ITEM_H))
            .mx(px(SIDE_X))
            .pl(px(6. + indent))
            .pr(px(6.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .rounded(t.radii.md)
            .text_size(t.text.body)
            .when(clickable, |d| d.cursor_pointer().tab_stop_ring(cx))
            .text_color(if active {
                t.colors.text
            } else {
                t.colors.nav_text
            })
            .when(active, |d| d.bg(t.colors.sidebar_active))
            .when(!active, |d| {
                d.hover(|d| d.bg(t.colors.row_hover).text_color(t.colors.text_secondary))
                    .active(|d| {
                        d.bg(ui::pressed_fill(
                            t.colors.row_hover,
                            t.mode == ui::Mode::Light,
                        ))
                    })
            })
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe(id.to_string()))
                    .when(!key.is_empty(), |d| {
                        d.child(ui::probe(format!("{id}:{key}")))
                    })
            })
            .when_some(v, |d, v| {
                d.on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                    // ⌘-click opens the page in a tab of its own.
                    if e.modifiers().platform {
                        this.open_in_new_tab(v.clone(), window, cx)
                    } else {
                        this.set_view(v.clone(), window, cx)
                    }
                }))
            })
            .child(icon(
                icon_name,
                metrics::NAV_ICON,
                icon_color.unwrap_or(if active {
                    t.colors.text
                } else {
                    t.colors.nav_text
                }),
            ))
            .child(
                div()
                    .when(grow_label, |d| d.flex_1())
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(label),
            )
    }

    /// One favourites row: icon, label, optional folder caret and a short right-aligned suffix.
    pub(crate) fn render_fav_row(
        &self,
        fav: &crate::screens::settings::SideFav,
        tint: Option<Hsla>,
        active: bool,
        v: Option<View>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let tint = fav.color.map(|c| gpui::rgb(c).into()).or(tint);
        let plain = !fav.folder && fav.suffix.is_empty();
        self.nav_row_base(
            "nav-fav",
            &fav.icon,
            fav.name.clone(),
            active,
            f32::from(fav.depth) * 14.,
            tint,
            plain,
            fav.name.clone(),
            cx,
            v,
        )
        .when(fav.folder, |d| {
            d.child(icon("caret-down-filled", 10., t.colors.nav_text))
        })
        .when(!plain, |d| {
            d.child(div().flex_1()).when(!fav.suffix.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(t.text.small)
                        .text_color(t.colors.nav_text)
                        .child(fav.suffix.clone()),
                )
            })
        })
        .into_any_element()
    }

    /// Collapsible section title (`Workspace`, `Favorites`, ...): click toggles `key`, the caret shows the state.
    pub(crate) fn render_section_label(
        &self,
        label: &str,
        key: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let open = self.nav.is_open(key);
        div()
            .id(gpui::SharedString::from(format!("section:{key}")))
            .pressable_toggled(label.to_string(), open)
            .mx(px(SIDE_X))
            .px(px(4.))
            .mt(px(18.))
            .mb(px(0.4))
            .h(px(metrics::SIDEBAR_ITEM_H))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(4.))
            .rounded(t.radii.md)
            .cursor_pointer()
            .text_size(t.text.small)
            .font_weight(FontWeight(500.))
            .text_color(t.colors.nav_text)
            .hover(|d| d.text_color(t.colors.text_secondary))
            .on_click(
                cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_nav_section(key, cx)),
            )
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe(format!("section:{key}")))
            })
            .child(label.to_string())
            .child(ui::sidebar_caret(
                gpui::SharedString::from(format!("section-caret:{key}")),
                open,
                10.,
                t.colors.nav_text,
            ))
            .into_any_element()
    }

    /// Round 26/28 px icon button (search, new issue).
    pub(crate) fn render_icon_button(
        &self,
        id: &'static str,
        name: &'static str,
        bg: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let t = theme(cx);
        div()
            .id(id)
            .pressable(name)
            .size(px(if bg { 26. } else { metrics::CONTROL_H }))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .when(bg, |d| {
                d.bg(t.colors.sidebar_active)
                    .border_1()
                    .border_color(t.colors.border_panel)
            })
            .hover(|d| d.bg(t.colors.control_active))
            .active(|d| {
                d.bg(ui::motion::pressed(
                    t.colors.control_active,
                    t.mode == ui::Mode::Light,
                ))
            })
            .child(icon(name, metrics::NAV_ICON, t.colors.text_secondary))
            .when(ui::probes_enabled(), |d| d.child(ui::probe(id.to_string())))
    }
}

/// The rows of a section or team folder, sliding open and shut under their header.
pub(super) fn fold_rows(
    id: impl Into<gpui::ElementId>,
    open: bool,
    rows: Vec<AnyElement>,
) -> AnyElement {
    let natural = rows.len() as f32 * metrics::SIDEBAR_ITEM_H;
    let body = div().w_full().flex_none().flex().flex_col().children(rows);
    ui::motion::collapse(id, open, natural, body).into_any_element()
}
