//! Presentational components (props in, elements out; no Tracklet entities). One file per
//! component or tight family; every file documents its props and states (rest / hover / pressed /
//! focus / selected / disabled) in its own `//!` header. Everything is re-exported flat from `ui`.
//!
//! Component map:
//! - `anchored_popover`: The one popover primitive (deferred + anchored, flips and fits in the window, dismiss, bounds for tests).
//! - `anchors`: Window-space bounds probes so pickers/popovers anchor to elements; capture probes; onboarding marker.
//! - `attachment_card`: 48 px attachment strip card and the file card (icon, name, size, progress, actions); `fmt_size`.
//! - `avatar`: Companion avatars (round for people, rounded square for agents) and the project symbol tile.
//! - `badge`: Tiny accent-soft text badge.
//! - `button`: 28 px button with kinds (primary, secondary, ghost, danger); focus ring, disabled.
//! - `checkbox`: 14 px checkboxes: row hover checkbox, form check box, picker checkbox.
//! - `chip`: Pills and chips: small chip, 24 px row pill, label pill, large chip, property chip.
//! - `column_chart`: Stacked / grouped column chart with y scale, tooltips, cursor and click-through.
//! - `dialog_card`: Centered dialog card (title row, body, footer) read as a dialog or alert dialog.
//! - `diamond`: Canvas-drawn diamond marker (milestone, start / target dates).
//! - `disclosure`: Caret that turns when its section opens.
//! - `emoji_picker`: Searchable, keyboard-driven emoji grid (body of a popover).
//! - `empty_state`: Line-drawn globe for empty states.
//! - `health`: Project health enum with glyph and pill.
//! - `icon`: Lucide / own icon by name, tinted.
//! - `icon_button`: 24 px ghost icon buttons (rail and card actions).
//! - `image_preview`: Inline image thumbnail, placeholder and preview sizing.
//! - `kbd`: Keycap chips (`kbd`, `shortcut_chip`).
//! - `list_semantics`: Accessibility roles of the lists and menus screens draw themselves.
//! - `markdown`: Markdown as a reading column (chat answers): code boxes, tables, lists, links.
//! - `focus`: Focus ring, tab stops, arrow-key roving, focus trap.
//! - `hover_fade`: Hover / pressed fill overlay that fades at the `fast` token.
//! - `loading`: Skeleton shimmer and spinner.
//! - `menu`: 32 px menu entry for popover menus.
//! - `nav_menu`: Keyboard-navigable popover menu (one cursor for keys and pointer, focus restore).
//! - `overlay_motion`: Overlay enter animation and scrim (honours reduced motion).
//! - `pointer_aim`: Whether a pointer is on its way into a submenu.
//! - `popover`: Popover panel shell and anchor-below helper.
//! - `priority_icon`: Priority glyph (none, urgent, high, medium, low).
//! - `progress_ring`: Donut progress ring and thin progress bar.
//! - `read_text`: Read-only text that can be selected and copied, and the window's selection layer.
//! - `rail_card`: A floating card of a side rail.
//! - `reaction_chip`: Emoji reaction pill with count (own reaction accented).
//! - `scope_chart`: Scope / started / completed burn-up chart and legend entry.
//! - `scroll_hint`: Edge fades and position thumb of a horizontally scrolling area.
//! - `scrollbar`: The scrollbar of a scroll area, shown while it moves.
//! - `segmented_control`: Segmented control container and segments.
//! - `select`: Select-style trigger button (label + chevron).
//! - `status_icon`: Workflow status glyph (backlog, todo, started, done, canceled).
//! - `swatch`: Round colour swatch for pickers.
//! - `calendar`: Month grid of a date picker (day cells, today / selected / cursor states).
//! - `table_row`: Table header cell, hoverable row and group band.
//! - `tab_pill`: Round header tab with a sliding active fill, its row, and `tab_button` (a pill as a tab).
//! - `text_field`: Bordered text field around `TextInput`, field state and inline error.
//! - `toggle`: 34x18 switch (stateful `toggle` and plain `switch`).
//! - `toast`: Toast card with slide-in and auto-dismiss fade.
//! - `tooltip`: Tooltip builder with optional keyboard hint.
//! - `view_bar`: The bar of tabs and view controls, and the round buttons of the page bars.
//! - `window_drag`: Areas that move the window like a title bar, and stand-in window buttons.

mod a11y_disabled;
mod anchored_popover;
mod anchors;
mod attachment_card;
mod avatar;
mod badge;
mod button;
mod calendar;
mod checkbox;
mod chip;
mod column_chart;
mod dialog_card;
mod diamond;
mod disclosure;
mod emoji_picker;
mod empty_state;
mod file_kind;
mod focus;
mod health;
pub mod hollow_switch;
mod hover_fade;
mod icon;
mod icon_button;
mod image_preview;
mod kbd;
mod list_semantics;
mod loading;
mod markdown;
mod menu;
mod nav_menu;
mod overlay_motion;
mod pointer_aim;
mod popover;
mod priority_icon;
mod progress_ring;
mod rail_card;
mod reaction_chip;
mod read_text;
mod scope_chart;
mod scroll_hint;
mod scrollbar;
mod segmented_control;
mod select;
mod status_icon;
mod swatch;
mod tab_pill;
mod table_row;
mod text_field;
mod toast;
mod toggle;
mod tooltip;
mod view_bar;
mod window_drag;

pub use anchored_popover::*;
pub use anchors::*;
pub use attachment_card::*;
pub use avatar::*;
pub use badge::*;
pub use button::*;
pub use calendar::*;
pub use checkbox::*;
pub use chip::*;
pub use column_chart::*;
pub use dialog_card::*;
pub use diamond::diamond;
pub use disclosure::*;
pub use emoji_picker::*;
pub use empty_state::*;
pub use file_kind::*;
pub use focus::*;
pub use health::*;
pub use hover_fade::*;
pub use icon::*;
pub use icon_button::*;
pub use image_preview::*;
pub use kbd::*;
pub use list_semantics::*;
pub use loading::*;
pub use markdown::*;
pub use menu::*;
pub use nav_menu::*;
pub use overlay_motion::*;
pub use pointer_aim::*;
pub use popover::*;
pub use priority_icon::*;
pub use progress_ring::*;
pub use rail_card::*;
pub use reaction_chip::*;
pub use read_text::*;
pub use scope_chart::*;
pub use scroll_hint::*;
pub use scrollbar::*;
pub use segmented_control::*;
pub use select::*;
pub use status_icon::*;
pub use swatch::*;
pub use tab_pill::*;
pub use table_row::*;
pub use text_field::*;
pub use toast::*;
pub use toggle::*;
pub use tooltip::*;
pub use view_bar::*;
pub use window_drag::*;

#[cfg(test)]
mod a11y_tests;
#[cfg(test)]
mod tests;
