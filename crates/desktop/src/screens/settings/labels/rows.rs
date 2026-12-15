//! One row of the labels tree (group header, label, usage, actions menu).
//!
//! Owns: `label_row_view`.
//! Entry points: used by `labels_page`.
//! Depends on: `labels` (parent).
use super::*;
use crate::i18n;

impl Tracklet {
    /// Label row view.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_label_row(
        &self,
        r: &LabelRow,
        child: bool,
        last_child: bool,
        is_group: bool,
        collapsed: bool,
        menu: &Option<Menu>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let key = r.id.unwrap_or_else(|| {
            Uuid::from_u128(
                r.full.len() as u128 * 7919 + r.full.bytes().map(u128::from).sum::<u128>(),
            )
        });
        let group: SharedString = format!("lrow-{}", key.as_u128() as usize).into();
        let open = r.id.is_some() && *menu == Some(Menu::Label(key));
        let full = r.full.clone();
        let lead = if is_group {
            div()
                .size(px(8.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .child(icon("layers", 12., t.colors.accent))
                .into_any_element()
        } else {
            div()
                .size(px(8.))
                .flex_none()
                .rounded_full()
                .bg(r.color)
                .into_any_element()
        };
        let (usage, last) = if r.usage > 0 {
            (
                i18n::counted(
                    r.usage,
                    i18n::MAC_SETTINGS_USAGE_ONE,
                    i18n::MAC_SETTINGS_USAGE_OTHER,
                ),
                r.last.map(ago_long).unwrap_or_default(),
            )
        } else {
            (String::new(), String::new())
        };
        let more = r.id.map(|id| {
            let items: Vec<ui::NavItem> = if open {
                let mut v = vec![
                    settings_menu_item(
                        "label-edit",
                        i18n::t(i18n::MAC_SETTINGS_EDIT_LABEL),
                        false,
                        None,
                        cx,
                        move |this, window, cx| this.open_label_dialog(Some(id), None, window, cx),
                    ),
                    settings_menu_item(
                        "label-merge",
                        i18n::t(i18n::MAC_SETTINGS_MERGE_INTO),
                        false,
                        None,
                        cx,
                        move |this, _, _| {
                            this.settings.dialog = Some(Dialog::Merge { from: id, to: None });
                        },
                    ),
                ];
                if !child {
                    let f = full.clone();
                    v.push(settings_menu_item(
                        "label-add",
                        i18n::t(i18n::MAC_SETTINGS_ADD_LABEL_TO_GROUP),
                        false,
                        None,
                        cx,
                        move |this, window, cx| {
                            this.open_label_dialog(None, Some(&format!("{f}/")), window, cx)
                        },
                    ));
                }
                v.push(settings_menu_item(
                    "label-delete",
                    i18n::t(i18n::MAC_SETTINGS_DELETE_LABEL),
                    true,
                    None,
                    cx,
                    move |this, _, _| {
                        this.settings.dialog = Some(Dialog::Confirm(Confirm::DeleteLabel(id)));
                    },
                ));
                v
            } else {
                vec![]
            };
            div()
                .absolute()
                .right(px(-32.))
                .top(px(10.))
                .child(
                    div()
                        .id(eid("label-more", id))
                        .pressable(i18n::t(i18n::MAC_SETTINGS_LABEL_ACTIONS))
                        .size(px(24.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .cursor_pointer()
                        .when(!open, |d| {
                            d.opacity(0.).group_hover(group.clone(), |s| s.opacity(1.))
                        })
                        .hover_bg(t.colors.control_active, t.radii.pill)
                        .focusable()
                        .focus_visible(|s| {
                            s.border_1().border_color(t.colors.border_focus).opacity(1.)
                        })
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.settings.menu = (this.settings.menu != Some(Menu::Label(id)))
                                .then_some(Menu::Label(id));
                            cx.notify();
                        }))
                        .child(ui::trigger_bounds(format!("label-more-{id}")))
                        .child(icon("ellipsis", 16., t.colors.text_secondary)),
                )
                .children(
                    open.then(|| {
                        settings_menu(
                            i18n::t(i18n::MAC_SETTINGS_LABEL_ACTIONS),
                            &format!("label-more-{id}"),
                            200.,
                            true,
                            items,
                            cx,
                        )
                    })
                    .flatten(),
                )
        });
        let name = r.short.clone();
        let g2 = r.full.clone();
        table_row(eid("label-row", key), 44., cx)
            .group(group)
            .relative()
            .pl(px(if child { 30.5 } else { 3. }))
            .child(lead)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .ml(px(13.))
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .text_size(t.text.body)
                    .text_color(t.colors.text)
                    .child(name),
            )
            .child(
                div()
                    .w(px(158.))
                    .flex_none()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_secondary)
                    .child(usage),
            )
            .child(
                div()
                    .w(px(102.))
                    .flex_none()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_secondary)
                    .child(last),
            )
            .child(
                div()
                    .w(px(78.))
                    .flex_none()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_secondary)
                    .child(fmt_day(r.created / 86_400_000)),
            )
            .children(is_group.then(|| {
                div()
                    .id(("label-caret", key.as_u128() as usize))
                    .absolute()
                    .left(px(-16.))
                    .top(px(17.))
                    .size(px(10.))
                    .cursor_pointer()
                    .rounded(t.radii.sm)
                    .hover_bg(t.colors.row_hover, t.radii.sm)
                    .child(icon(
                        if collapsed {
                            "chevron-right"
                        } else {
                            "caret-down-filled"
                        },
                        10.,
                        t.colors.text_tertiary,
                    ))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if !this.settings.collapsed.remove(&g2) {
                            this.settings.collapsed.insert(g2.clone());
                        }
                        cx.notify();
                    }))
            }))
            .children(child.then(|| {
                // tree connector: vertical hairline + elbow into the dot
                div()
                    .absolute()
                    .left(px(10.))
                    .top(px(-1.))
                    .w(px(12.))
                    .h(px(if last_child { 23. } else { 45. }))
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .w(px(1.))
                            .h_full()
                            .bg(t.colors.border_strong),
                    )
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top(px(14.))
                            .w(px(12.))
                            .h(px(8.))
                            .rounded_bl(px(6.))
                            .border_l_1()
                            .border_b_1()
                            .border_color(t.colors.border_strong),
                    )
            }))
            .children(more)
            .into_any_element()
    }
}
