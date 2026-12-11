//! Tracklet component library on top of GPUI: theme tokens, motion, embedded assets, components,
//! text / rich-text input. Re-exports only; `init` registers fonts, theme and key bindings.
//! Layout: `theme`, `chart_theme` (data mark colours), `motion`, `assets/`, `components/` (see its header for the map), `input/`,
//! `foundation` (gpui-base under the controls), `i18n` (words and language), `a11y` (test reads of accessibility), `right_click`.
#[cfg(any(test, feature = "test-support"))]
pub mod a11y;
mod announce;
pub mod assets;
mod chart_theme;
pub mod components;
mod font_smoothing;
mod foundation;
pub mod i18n;
pub mod input;
pub mod modality;
pub mod motion;
mod right_click;
pub mod theme;

#[cfg(any(test, feature = "test-support"))]
pub use announce::said_choice;
pub use announce::{announce, announce_choice, forget_choice};
pub use assets::Assets;
pub use chart_theme::{CHART_SERIES, ChartColors};
pub use components::*;
pub use font_smoothing::off_by_default as turn_font_smoothing_off;
pub use foundation::{changed, set_theme};
/// The controls some component functions return (their `on_click` / `on_change` and so on).
pub use gpui_base::{Button, Checkbox, CheckboxState, Switch, Tab, Tabs};
pub use input::{TextInput, TextInputEvent};
pub use right_click::{claim_right_click, reset_right_click, right_click_claimed};
pub use theme::{
    Colors, FONT_DISPLAY, FONT_MONO, FONT_UI, Mode, Theme, avatar_color, metrics, parse_hex,
    tabular_digits, theme,
};

/// Register fonts, the default dark theme and text-input key bindings.
pub fn init(cx: &mut gpui::App) {
    let _ = cx.text_system().add_fonts(
        assets::INTER
            .iter()
            .map(|b| std::borrow::Cow::Borrowed(*b))
            .collect(),
    );
    #[cfg(target_family = "wasm")]
    let _ = cx
        .text_system()
        .add_fonts(vec![std::borrow::Cow::Borrowed(assets::WEB_FALLBACK)]);
    foundation::init(cx);
    set_theme(Theme::dark(), cx);
    input::init(cx);
    modality::install(cx);
    components::install_focus_memory(cx);
}
