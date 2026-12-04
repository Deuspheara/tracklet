//! `--capture <out.png> --route <r> [--fixture <name>] --theme dark|light --size WxH
//! [--viewport WxH] [--scale n] [--state <s>]`: open a background-only offscreen window on
//! deterministic fixture data, wait until it has settled, render it to a PNG, exit. Blank captures
//! (all pixels identical) are reported as failures.
//!
//! `--size`/`--viewport` are LOGICAL pixels (`--viewport` is an alias, e.g. `--viewport 1366x768`
//! for the reference viewport). `--scale` (default 2) is the output pixel ratio: the Metal
//! offscreen render always uses the display's backing scale, so when it differs from `--scale`
//! the PNG is resampled with ImageMagick to `size x scale`.
//!
//! Owns: the capture CLI (`args`), route/state set-up (`routes`, `states`), the offscreen window
//! lifecycle (`window`) and PNG saving/validation (`save`). Entry points: `parse`, `run`.
//! Not allowed: imported by screens (dev/test only).
mod accessibility;
mod args;
mod block_states;
mod description_states;
mod document_states;
mod github;
mod import;
mod insights;
mod issue_states;
mod popover_states;
mod qa_states;
mod routes;
mod save;
mod states;
mod templates;
mod window;

pub use args::{Args, parse};
#[cfg(test)]
pub(crate) use routes::apply_route;
pub use save::is_blank;
pub(crate) use save::rescale;
pub use window::{go_background_pub, run};
