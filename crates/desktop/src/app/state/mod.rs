//! Plain state types held by `Tracklet` (overlays, picker, palette, create draft, detail, navigation, favourites, outside links).
//! Owns: data only; mutations live in `app/actions`.
mod picker;
pub use picker::*;
mod palette;
pub use palette::*;
mod create;
pub use create::*;
mod detail;
mod document;
pub use detail::*;
pub use document::*;
mod overlay;
pub use overlay::*;
mod initiative;
pub use initiative::*;
mod favorites;
mod import;
pub use favorites::*;
pub use import::*;
mod nav;
pub use nav::*;
mod tabs;
pub use tabs::*;
mod links;
pub use links::*;
mod toast_clock;
pub use toast_clock::*;
pub(crate) mod date_parse;
