//! Help sheet state: current page, query input and the `Shortcut` row type.
//! Owns: `HelpUi`, `HelpPage`, `Shortcut`, `GROUPS`.
//! Not allowed: rendering.
use super::*;
use crate::i18n;

/// Which page the help sheet shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HelpPage {
    Help,
    Shortcuts,
}

/// Help sheet state (page, query input).
pub struct HelpUi {
    pub open: bool,
    pub page: HelpPage,
    pub input: Entity<TextInput>,
    pub _sub: gpui::Subscription,
}

impl HelpUi {
    /// Build the state and its text-input subscriptions.
    pub fn new(window: &mut Window, cx: &mut Context<Tracklet>) -> HelpUi {
        let input = cx.new(|cx| TextInput::new(cx, i18n::t(i18n::MAC_HELP_SEARCH), false));
        let sub = cx.subscribe_in(
            &input,
            window,
            |this: &mut Tracklet, _, ev: &TextInputEvent, window, cx| match ev {
                TextInputEvent::Changed { .. } => cx.notify(),
                TextInputEvent::Cancel => this.close_help(window, cx),
                _ => {}
            },
        );
        HelpUi {
            open: false,
            page: HelpPage::Shortcuts,
            input,
            _sub: sub,
        }
    }
}

// ------------------------------------------------------------------------------------ model
/// One row of the sheet: a label and one or more key sequences (alternatives).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Shortcut {
    pub group: &'static str,
    pub label: String,
    /// Each alternative is a chord: a list of keystrokes, each a list of keycap labels.
    pub keys: Vec<Vec<Vec<String>>>,
}

/// Fixed display order of the groups.
pub(crate) const GROUPS: [&str; 6] = [
    "General",
    "Navigation",
    "Issues",
    "Views",
    "Inbox",
    "Command menu",
];

/// The group's heading in the user's language; `Shortcut::group` itself stays English.
pub(super) fn group_title(group: &str) -> &'static str {
    i18n::t(match group {
        "General" => i18n::MAC_HELP_GROUP_GENERAL,
        "Navigation" => i18n::MAC_HELP_GROUP_NAVIGATION,
        "Issues" => i18n::MAC_HELP_GROUP_ISSUES,
        "Views" => i18n::MAC_HELP_GROUP_VIEWS,
        "Inbox" => i18n::MAC_HELP_GROUP_INBOX,
        "Command menu" => i18n::MAC_HELP_GROUP_COMMAND_MENU,
        _ => i18n::MAC_HELP_GROUP_OTHER,
    })
}
