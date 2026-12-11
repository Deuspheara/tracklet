//! Floating bulk action bar shown while issues are multi-selected: count, status / assignee /
//! priority / labels pickers, archive, clear. Pickers reuse the context-menu submenu pages.
//!
//! Owns: the bar layout and the picker anchors (`KEYS`).
//! Entry points: `Tracklet::render_bulk_bar` (called by `filters::render_menu_overlays`).
//! Depends on: `filters` (menu state), `menus` (`CtxAct` pages).
use super::filters::*;
use super::*;
use crate::i18n;
use gpui::point;

/// Space a list leaves under its last row while the bar floats over it.
pub(crate) const BULK_CLEARANCE: f32 = 72.;

const KEYS: [&str; 4] = [
    "fx-bulk-status",
    "fx-bulk-assign",
    "fx-bulk-priority",
    "fx-bulk-labels",
];

impl Tracklet {
    /// Open the picker submenu `sub` above the bar button anchored at `key`.
    fn open_bulk_picker(
        &mut self,
        sub: Sub,
        key: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let targets: Vec<Uuid> = self.multi.iter().copied().collect();
        let at = anchor_of(cx, key)
            .map(|b| point(b.left(), b.top() - px(6.)))
            .unwrap_or(point(px(600.), px(800.)));
        let mut m = Menu::new(MenuKind::Ctx {
            at,
            targets,
            up: true,
        });
        m.solo = true;
        m.level = 1;
        m.sub = Some(sub);
        self.open_menu(m, window, cx);
    }

    /// The floating bar, or `None` when nothing is selected / the view has no list.
    pub(crate) fn render_bulk_bar(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let n = self.multi.len();
        let listy = matches!(
            self.view,
            View::Team(_)
                | View::Board(_)
                | View::MyIssues
                | View::Project(_)
                | View::Cycle(_)
                | View::Saved(_)
        );
        if n == 0 || !listy || self.detail.is_some() {
            return None;
        }
        let t = theme(cx);
        let btn = |id: &'static str, ic: &'static str, label: &'static str, key: &'static str| {
            div()
                .id(id)
                .pressable(label)
                .relative()
                .h(px(28.))
                .px(px(8.))
                .flex()
                .flex_none()
                .items_center()
                .gap(px(6.))
                .rounded_full()
                .text_size(t.text.small)
                .font_weight(FontWeight(500.))
                .text_color(t.colors.text_secondary)
                .cursor_pointer()
                .hover_bg(t.colors.row_hover, t.radii.pill)
                .child(anchor_probe(key))
                .child(icon(ic, 14., t.colors.text_tertiary))
                .child(label)
        };
        let divider = || {
            div()
                .w(px(1.))
                .h(px(16.))
                .mx(px(4.))
                .flex_none()
                .bg(t.colors.border_strong)
        };
        let bar = div()
            .h(px(40.))
            .px(px(6.))
            .flex()
            .items_center()
            .gap(px(2.))
            .rounded(t.radii.xl)
            .bg(t.colors.popover)
            .border_1()
            .border_color(t.colors.border_strong)
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .id("fx-bulk-clear")
                    .pressable(i18n::t(i18n::MAC_LISTS_CLEAR_SELECTION))
                    .size(px(28.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .cursor_pointer()
                    .hover_bg(t.colors.row_hover, t.radii.pill)
                    .child(anchor_probe("fx-bulk-clear"))
                    .child(icon("x", 14., t.colors.text_tertiary))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.list_ui.drop_anchor();
                        this.multi.clear();
                        cx.notify();
                    })),
            )
            .child(ui::motion::swap(
                "fx-bulk-count",
                n,
                ui::motion::Enter::count(),
                div()
                    .px(px(6.))
                    .text_size(t.text.body)
                    .font_weight(FontWeight(500.))
                    .text_color(t.colors.text)
                    .child(i18n::fill(i18n::t(i18n::MAC_LISTS_N_SELECTED), "n", n)),
            ))
            .child(divider())
            .child(
                btn(
                    "fx-bulk-b-status",
                    "status-progress",
                    i18n::t(i18n::MAC_LISTS_STATUS),
                    KEYS[0],
                )
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.open_bulk_picker(Sub::Status, KEYS[0], window, cx)
                })),
            )
            .child(
                btn(
                    "fx-bulk-b-assign",
                    "circle-user-round",
                    i18n::t(i18n::MAC_LISTS_ASSIGNEE),
                    KEYS[1],
                )
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.open_bulk_picker(Sub::Assign, KEYS[1], window, cx)
                })),
            )
            .child(
                btn(
                    "fx-bulk-b-priority",
                    "priority-high",
                    i18n::t(i18n::MAC_LISTS_PRIORITY),
                    KEYS[2],
                )
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.open_bulk_picker(Sub::Priority, KEYS[2], window, cx)
                })),
            )
            .child(
                btn(
                    "fx-bulk-b-labels",
                    "tag",
                    i18n::t(i18n::MAC_LISTS_LABELS),
                    KEYS[3],
                )
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.open_bulk_picker(Sub::Labels, KEYS[3], window, cx)
                })),
            )
            .child(divider())
            .child(
                btn(
                    "fx-bulk-b-archive",
                    "archive",
                    i18n::t(i18n::MAC_LISTS_ARCHIVE),
                    "fx-bulk-archive",
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.archive_targets(cx))),
            );
        Some(
            div()
                .id("fx-bulk")
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(24.))
                // Centred over the page, whatever the sidebar takes.
                .pl(px(self.nav.sidebar_width_now()))
                .flex()
                .justify_center()
                .child(ui::enter(
                    div().child(bar),
                    "fx-bulk-bar",
                    ui::motion::BASE,
                    |el, d| el.opacity(d).mb(px(-8. * (1. - d))),
                ))
                .into_any_element(),
        )
    }
}
