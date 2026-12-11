//! Help side sheet: `?` opens the shortcuts page, the sidebar button the help page.
//! Owns: open / close handlers and the gpui actions.
//! Entry points: `Tracklet::open_help`, `Tracklet::render_help_sheet`.
//! Depends on: `rows_from_keymap` (generated rows), `sheet` (rendering), `state`.
mod rows_from_keymap;
mod sheet;
mod state;
#[cfg(test)]
mod tests;

use super::*;
use gpui::{Entity, actions};
pub(crate) use rows_from_keymap::{live_shortcuts, matches};
use state::group_title;
pub(crate) use state::{GROUPS, Shortcut};
pub use state::{HelpPage, HelpUi};
use ui::input::{TextInput, TextInputEvent};
use ui::{enter, scrim};

actions!(tracklet, [OpenHelp, OpenShortcuts]);

const PANEL_W: f32 = 364.;

impl Tracklet {
    /// Open the help sheet on the given page.
    pub(crate) fn open_help(
        &mut self,
        page: HelpPage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.help.open = true;
        self.help.page = page;
        self.help.input.update(cx, |i, cx| i.set_text("", cx));
        focus_input(&self.help.input, window, cx);
        cx.notify();
    }

    /// Close the help sheet and restore focus.
    pub(crate) fn close_help(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.help.open {
            self.help.open = false;
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }
}
