//! Inline property editing: wraps a property drawn on a list row or board card so that a click
//! opens its picker anchored there, without opening the issue.
//!
//! Owns: `Prop`, `PropTrigger` (`prop_trigger`), `open_inline_picker`.
//! Entry points: `prop_trigger` (rows and cards).
//! Depends on: `Tracklet::open_picker_for`, `ui::{trigger_bounds, hover_bg}`.
//! Not allowed: mutating issues (the picker does).
use super::status_time::status_time_tip;
use super::*;
use crate::i18n;
use gpui::{Modifiers, Pixels, SharedString, Stateful, WeakEntity};

/// A property that can be edited where it is shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Prop {
    Priority,
    Status,
    Assignee,
    Labels,
    Project,
    Due,
    Estimate,
}

impl Prop {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Prop::Priority => "priority",
            Prop::Status => "status",
            Prop::Assignee => "assignee",
            Prop::Labels => "labels",
            Prop::Project => "project",
            Prop::Due => "due",
            Prop::Estimate => "estimate",
        }
    }
    fn picker(self) -> PickerKind {
        match self {
            Prop::Priority => PickerKind::Priority,
            Prop::Status => PickerKind::Status,
            Prop::Assignee => PickerKind::Assignee,
            Prop::Labels => PickerKind::Label,
            Prop::Project => PickerKind::Project,
            Prop::Due => PickerKind::Due,
            Prop::Estimate => PickerKind::Estimate,
        }
    }
}

/// Bounds key of property `prop` of `issue` on `surface` ("row" or "card").
pub(crate) fn prop_key(surface: &str, prop: Prop, issue: Uuid) -> String {
    format!("{surface}-{}:{issue}", prop.name())
}

/// The clickable shell of one inline property: pointer cursor, a hover fill under the content, the
/// click opening the picker. The caller sizes it and adds the content with `.child(..)`.
pub(crate) fn prop_trigger(
    app: &WeakEntity<Tracklet>,
    surface: &str,
    prop: Prop,
    issue: Uuid,
    radius: Pixels,
    cx: &App,
) -> Stateful<gpui::Div> {
    let key: SharedString = prop_key(surface, prop, issue).into();
    let app = app.clone();
    let click_key = key.clone();
    let fill = theme(cx).colors.control_active;
    let times = (prop == Prop::Status).then(|| {
        status_time_tip(
            app.clone(),
            issue,
            i18n::t(i18n::MAC_SERVICES_SET_STATUS),
            None,
        )
    });
    div()
        .id((prop.name(), issue.as_u128() as usize))
        .pressable(prop.name())
        .when_some(times, |d, times| {
            d.tooltip_show_delay(ui::motion::tooltip_delay())
                .tooltip(times)
        })
        .relative()
        .rounded(radius)
        .cursor_pointer()
        .child(ui::trigger_bounds(key))
        .hover_bg(fill, radius)
        // Neither the row's click nor its drag starts on a property.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |ev: &ClickEvent, window, cx| {
            cx.stop_propagation();
            let m = ev.modifiers();
            let key = click_key.clone();
            app.update(cx, |t, cx| {
                t.open_inline_picker(prop, issue, &key, m, window, cx)
            })
            .ok();
        })
}

/// A 20 px hit box centred on a `size` px glyph without changing the layout around it.
pub(crate) fn glyph_trigger(
    app: &WeakEntity<Tracklet>,
    surface: &str,
    prop: Prop,
    issue: Uuid,
    size: f32,
    glyph: impl IntoElement,
    cx: &App,
) -> gpui::Div {
    const HIT: f32 = 20.;
    let radius = theme(cx).radii.md;
    div().relative().size(px(size)).flex_none().child(
        prop_trigger(app, surface, prop, issue, radius, cx)
            .absolute()
            .top(px((size - HIT) / 2.))
            .left(px((size - HIT) / 2.))
            .size(px(HIT))
            .flex()
            .items_center()
            .justify_center()
            .child(glyph),
    )
}

impl Tracklet {
    /// Open the picker of `prop` for `issue` (or for the whole selection when it is part of it),
    /// anchored on the clicked property. With selection modifiers the click selects instead.
    pub(crate) fn open_inline_picker(
        &mut self,
        prop: Prop,
        issue: Uuid,
        key: &str,
        modifiers: Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if modifiers.shift || modifiers.platform {
            self.click_select(issue, modifiers, cx);
            return;
        }
        let at = ui::bounds_of(cx, key);
        let mut targets: Vec<Uuid> = if self.multi.contains(&issue) {
            self.multi.iter().copied().collect()
        } else {
            vec![issue]
        };
        if let Some(ix) = self.query.ids().iter().position(|x| *x == issue) {
            self.cursor = ix;
            self.list_ui.header = None;
        }
        team_list::KBD_NAV.store(false, std::sync::atomic::Ordering::Relaxed);
        // The picker reads the current value from its first target: make that the clicked issue.
        if let Some(i) = targets.iter().position(|t| *t == issue) {
            targets.swap(0, i);
        }
        self.open_picker_for(prop.picker(), targets, window, cx);
        self.list_ui.picker_anchor = at;
        if let Some(p) = &mut self.picker {
            p.anchor = at.map(|b| b.bottom_left());
        }
        cx.notify();
    }
}
