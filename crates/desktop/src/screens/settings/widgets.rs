//! Shared form helpers for settings pages.
//!
//! Owns: `section_head`, `card`, `setting_row`, `settings_menu` / `settings_menu_item` (`ui::nav_menu`).
//! Entry points: called by every settings page.
//! Depends on: `ui` theme tokens.
use super::*;

/// Section heading + description above a card (15/510 + 13 tertiary).
pub(crate) fn section_head(title: &str, desc: Option<&str>, cx: &App) -> Div {
    let t = theme(cx);
    div()
        .mt(px(32.))
        .mb(px(12.))
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .text_size(t.text.title)
                .font_weight(FontWeight(500.))
                .text_color(t.colors.text)
                .child(title.to_string()),
        )
        .children(desc.map(|d| {
            div()
                .text_size(t.text.body)
                .text_color(t.colors.text_meta)
                .child(d.to_string())
        }))
}

/// Grouped card (raised, 8 radius, 1px hairline, rows separated by hairlines).
pub(crate) fn card(rows: Vec<AnyElement>, cx: &App) -> Div {
    let t = theme(cx);
    let n = rows.len();
    div()
        .flex()
        .flex_col()
        .rounded(t.radii.lg)
        .border_1()
        .border_color(t.colors.border_subtle)
        .bg(t.colors.raised)
        .children(rows.into_iter().enumerate().map(|(i, r)| {
            div()
                .when(i + 1 < n, |d| {
                    d.border_b_1().border_color(t.colors.border_subtle)
                })
                .child(r)
        }))
}

/// The square that stands for a service or an app in a list: a neutral icon, or a brand's own
/// mark where its rules allow it (`assets/icons/brands`), in black or white.
pub(crate) fn tile(mark: &str, cx: &App) -> Div {
    let t = theme(cx);
    div()
        .size(px(32.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(t.radii.md)
        .border_1()
        .border_color(t.colors.border_subtle)
        .child(icon(mark, 16., t.colors.text))
}

/// A state in a few words: tinted with a dot when `tone` is given, quiet text otherwise.
pub(crate) fn state_pill(
    label: impl Into<SharedString>,
    tone: Option<gpui::Hsla>,
    cx: &App,
) -> Div {
    let t = theme(cx);
    div()
        .flex_none()
        .h(px(22.))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(t.radii.md)
        .text_size(t.text.small)
        .text_color(tone.unwrap_or(t.colors.text_meta))
        .when_some(tone, |d, tone| {
            d.bg(tone.opacity(0.14))
                .child(div().size(px(6.)).rounded_full().bg(tone))
        })
        .child(label.into())
}

/// Card row: title + description on the left, control on the right.
pub(crate) fn setting_row(title: &str, desc: Option<&str>, control: AnyElement, cx: &App) -> Div {
    let t = theme(cx);
    div()
        .min_h(px(60.))
        .px(px(12.))
        .py(px(8.))
        .flex()
        .items_center()
        .gap(px(16.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(t.text.body)
                        .font_weight(FontWeight(500.))
                        .text_color(t.colors.text)
                        .child(title.to_string()),
                )
                .children(desc.map(|d| {
                    div()
                        .text_size(t.text.small)
                        .text_color(t.colors.text_meta)
                        .child(d.to_string())
                })),
        )
        .child(div().flex_none().child(control))
}

/// Menu of a settings trigger (`trigger` = its `ui::trigger_bounds` key): a keyboard-navigable
/// `ui::nav_menu` anchored below it, right-aligned (`end`) or left-aligned.
pub(crate) fn settings_menu(
    name: &'static str,
    trigger: &str,
    w: f32,
    end: bool,
    items: Vec<ui::NavItem>,
    cx: &mut Context<Tracklet>,
) -> Option<AnyElement> {
    let anchor = shared::popover::trigger(cx, trigger)?;
    shared::popover::inline(
        ui::nav_menu(
            "settings-menu",
            name,
            anchor,
            popover_shell(w, cx).gap(px(1.)),
        )
        .items(items)
        .align(if end {
            ui::Align::End
        } else {
            ui::Align::Start
        })
        .priority(30)
        .page(trigger.to_string())
        .on_close(shared::popover::dismiss_with(cx, |this, _, cx| {
            this.settings.menu = None;
            cx.notify();
        }))
        .into_any_element(),
    )
}

/// A row of a `settings_menu` closing the menu, then running `run`. `choice` is `None` for an
/// action; for one of a set it says whether this is the chosen one (tick, cursor starts there).
pub(crate) fn settings_menu_item(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    danger: bool,
    choice: Option<bool>,
    cx: &mut Context<Tracklet>,
    run: impl Fn(&mut Tracklet, &mut Window, &mut Context<Tracklet>) + 'static,
) -> ui::NavItem {
    let label: SharedString = label.into();
    let check = theme(cx).colors.text_secondary;
    let row = ui::menu_row(id, danger, cx)
        .child(div().flex_1().child(label.clone()))
        .when(choice == Some(true), |d| d.child(icon("check", 14., check)));
    let run = shared::popover::dismiss_with(cx, move |this, window, cx| {
        this.settings.menu = None;
        run(this, window, cx);
        cx.notify();
    });
    let item = ui::NavItem::new(row, run).label(label);
    match choice {
        Some(on) => item.choice(on),
        None => item,
    }
}

/// Label text.
pub(crate) fn label_text(s: &'static str, cx: &App) -> Div {
    let t = theme(cx);
    div()
        .mb(px(8.))
        .text_size(t.text.body)
        .font_weight(FontWeight(500.))
        .text_color(t.colors.text)
        .child(s)
}
