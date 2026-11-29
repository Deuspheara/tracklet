//! The behaviour layer under our components: GPUI Kit's `gpui-base` (unstyled interaction, focus,
//! keyboard and accessibility). Our components wrap its controls and give them our look
//! (ADR 0019). No other crate names it.
//!
//! Owns: `init`, `set_theme`, `changed`. Entry points: `ui::init`, and `ui::set_theme` wherever the theme
//! changes. Not allowed: styles of a particular component (those are in `components/`).
use crate::motion;
use crate::theme::{Mode, Theme};
use gpui::{App, ClickEvent, Context, Window, px};

/// Set up the foundation: its global state, key contexts and the system's reduced-motion choice.
pub(crate) fn init(cx: &mut App) {
    gpui_base::init(cx);
    // One reduced-motion answer for our helpers, GPUI's animations and the foundation's.
    motion::follow_system(cx);
}

/// `cx.listener` for a control's `on_change`, which passes the new value before the click.
pub fn changed<V: 'static, T: 'static>(
    cx: &Context<V>,
    on: impl Fn(&mut V, T, &mut Window, &mut Context<V>) + 'static,
) -> impl Fn(T, &ClickEvent, &mut Window, &mut App) + 'static {
    let view = cx.weak_entity();
    move |value, _, window, cx| {
        // A view that is gone has nothing to change.
        let _ = view.update(cx, |view, cx| on(view, value, window, cx));
    }
}

/// A thin rounded thumb that shows while the content moves and darkens under the pointer.
fn scrollbar_theme(theme: &Theme) -> gpui_base::ScrollbarTheme {
    use gpui_base::{ScrollbarMotion, ScrollbarStyles, ScrollbarTheme, ScrollbarThumbStyle};
    let c = theme.colors;
    let clear = gpui::transparent_black();
    let thumb = move |t: ScrollbarThumbStyle, alpha: f32| {
        t.bg(c.text_tertiary.opacity(alpha))
            .width(px(6.))
            .inset(px(3.))
            .radius(px(3.))
            .min_length(px(32.))
    };
    let styles = ScrollbarStyles::default()
        .track(|t| t.bg(clear).border_color(clear).width(px(12.)))
        .track_hover(|t| t.bg(clear).border_color(clear))
        .track_active(|t| t.bg(clear).border_color(clear))
        .thumb(|t| thumb(t, 0.45))
        .thumb_hover(|t| thumb(t, 0.75))
        .thumb_active(|t| thumb(t, 0.9));
    ScrollbarTheme::new().with_styles(styles).with_motion(
        ScrollbarMotion::default()
            .with_idle(motion::SCROLLBAR_IDLE)
            .with_enter(motion::FAST)
            .with_exit(motion::SLOW)
            .with_expand(motion::FAST),
    )
}

/// Make `theme` the app's theme, for our components and for the foundation's defaults (caret,
/// selection, focus ring, scrollbars).
pub fn set_theme(theme: Theme, cx: &mut App) {
    let c = theme.colors;
    let base = gpui_base::Theme::global_mut(cx);
    base.appearance = match theme.mode {
        Mode::Dark => gpui_base::ThemeAppearance::Dark,
        Mode::Light => gpui_base::ThemeAppearance::Light,
    };
    let t = &mut base.tokens.colors;
    t.background = c.bg;
    t.foreground = c.text;
    t.surface = c.surface;
    t.surface_foreground = c.text;
    t.primary = c.accent;
    t.primary_foreground = c.accent_fg;
    t.secondary = c.control;
    t.secondary_foreground = c.text;
    t.muted = c.control;
    t.muted_foreground = c.text_tertiary;
    t.accent = c.row_hover;
    t.accent_foreground = c.text;
    t.destructive = c.danger;
    t.destructive_foreground = c.accent_fg;
    t.border = c.border;
    t.input = c.border_strong;
    t.ring = c.border_focus;
    t.selection = c.accent.opacity(0.3);
    let r = &mut base.tokens.radius;
    r.sm = theme.radii.sm;
    r.md = theme.radii.md;
    r.lg = theme.radii.lg;
    r.xl = theme.radii.xl;
    base.scrollbar = scrollbar_theme(&theme);
    cx.set_global(theme);
}
