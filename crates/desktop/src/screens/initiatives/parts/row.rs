//! One row of the initiatives list.
//! Owns: `RowPlace`, `render_initiative_list_row`, `initiative_glyph`.
//! States: rest, cursor (keyboard or pointer, one row at a time); the `...` button keeps its
//! slot and shows on the row under the pointer or the cursor.
//! Depends on: `app/actions/initiatives.rs` (progress, updates).
use super::super::*;
use crate::data::health_from_i64;
use crate::i18n;
use crate::screens::projects::label_dot;
use gpui::{MouseDownEvent, MouseMoveEvent, SharedString};

/// How far each level of the outline is set in.
const INDENT: f32 = 20.;

/// Where a row stands in the list.
pub(in super::super) struct RowPlace {
    /// Levels under the top of its group's outline.
    pub depth: usize,
    /// How many rows of the same initiative stand above (one per label when grouped so).
    pub repeat: usize,
    /// The parent's name, when the parent is not the row above in the outline.
    pub parent: Option<String>,
}

impl Tracklet {
    /// The glyph of an initiative in its colour.
    pub(crate) fn initiative_glyph(&self, color: Hsla, size: f32) -> AnyElement {
        div()
            .flex_none()
            .child(icon("target", size, color))
            .into_any_element()
    }

    pub(in super::super) fn render_initiative_list_row(
        &mut self,
        r: &InitiativeRow,
        place: RowPlace,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let id = r.id;
        let on = self.init_ui.cursor == Some(id)
            || matches!(self.init_ui.menu, Some(InitMenu::Row(m, ..)) if m == id);
        let scope = self.initiative_scope(id);
        let count = self.initiative_family_projects(id).len();
        let health = self
            .initiative_updates(id)
            .first()
            .map(|u| health_from_i64(u.health));
        let again = match place.repeat {
            0 => String::new(),
            n => format!("-{n}"),
        };
        let group: SharedString = format!("init-row-{id}{again}").into();
        let key = group.to_string();
        let menu_key = format!("init-row-more-{id}{again}");
        let indent = INDENT * place.depth as f32;
        let labels: Vec<(String, Hsla)> = r
            .labels
            .iter()
            .filter_map(|l| self.lookup.labels.get(l))
            .map(|l| (l.name.clone(), l.color))
            .collect();
        let more = labels.len().saturating_sub(2);
        let owner = r.owner.map(|u| self.lookup.user_name(u));
        div()
            .id(group.clone())
            .pressable_selected(r.name.clone(), on)
            .group(group.clone())
            .relative()
            .when(ui::probes_enabled(), |d| d.child(ui::probe(key)))
            .h(px(44.))
            .flex_none()
            .pl(px(24. + indent))
            .pr(px(12.))
            .flex()
            .items_center()
            .gap(px(12.))
            .cursor_pointer()
            .when(on, |d| d.bg(t.colors.row_hover))
            .on_mouse_move(
                cx.listener(move |this, _: &MouseMoveEvent, _, cx| {
                    this.hover_initiative_row(id, cx)
                }),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open_initiative(id, window, cx)
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    let (x, y) = (f32::from(e.position.x), f32::from(e.position.y));
                    ui::claim_right_click();
                    this.init_ui.menu = Some(InitMenu::Row(id, x, y));
                    cx.notify();
                }),
            )
            .child(priority_icon(r.priority, cx))
            .child(self.initiative_glyph(r.color, 16.))
            .child(
                div()
                    .w(px(260. - indent))
                    .flex_none()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(t.text.body)
                    .font_weight(FontWeight(500.))
                    .text_color(t.colors.text)
                    .child(r.name.clone()),
            )
            .children(place.parent.map(|name| {
                div()
                    .max_w(px(160.))
                    .flex_none()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_meta)
                    .child(i18n::fill(
                        i18n::t(i18n::MAC_INITIATIVES_UNDER_NAMED),
                        "name",
                        name,
                    ))
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .child(r.summary.clone()),
            )
            .children(labels.into_iter().take(2).map(|(name, color)| {
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(4.))
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .child(label_dot(color))
                    .child(name)
            }))
            .children((more > 0).then(|| {
                div()
                    .flex_none()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_meta)
                    .child(format!("+{more}"))
            }))
            .children(health.map(|h| health_pill(h, cx)))
            .child(div().w(px(20.)).flex_none().child(match &owner {
                Some(n) => avatar(n, false, 20.).into_any_element(),
                None => icon("circle-user-round", 20., t.colors.text_quaternary).into_any_element(),
            }))
            .child(
                div()
                    .w(px(56.))
                    .flex_none()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_meta)
                    .child(r.target.map(fmt_day).unwrap_or_default()),
            )
            .child(
                div()
                    .w(px(72.))
                    .flex_none()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .child(if count == 1 {
                        i18n::t(i18n::MAC_INITIATIVES_ONE_PROJECT).to_string()
                    } else {
                        i18n::fill(i18n::t(i18n::MAC_INITIATIVES_N_PROJECTS), "n", count)
                    }),
            )
            .child(
                div()
                    .w(px(88.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(progress_bar(
                        "initiative-progress",
                        scope.frac(),
                        40.,
                        4.,
                        cx,
                    ))
                    .child(
                        div()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_secondary)
                            .child(format!("{}%", scope.percent())),
                    ),
            )
            .child(
                div()
                    .id(SharedString::from(menu_key.clone()))
                    .pressable(i18n::t(i18n::MAC_INITIATIVES_INITIATIVE_ACTIONS))
                    .relative()
                    .child(ui::trigger_bounds(menu_key))
                    .size(px(24.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .when(!on, |d| d.opacity(0.).group_hover(group, |s| s.opacity(1.)))
                    .hover_bg(t.colors.control_active, t.radii.pill)
                    .child(icon("ellipsis", 14., t.colors.text_tertiary))
                    .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        let at = e.position();
                        this.init_ui.menu =
                            Some(InitMenu::Row(id, f32::from(at.x), f32::from(at.y)));
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    /// The pointer moved over a row: the cursor follows, so one row is lit.
    pub(in super::super) fn hover_initiative_row(&mut self, id: Uuid, cx: &mut Context<Self>) {
        if self.init_ui.cursor != Some(id) && self.init_ui.menu.is_none() {
            self.init_ui.cursor = Some(id);
            cx.notify();
        }
    }
}
