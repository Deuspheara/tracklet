//! Local per-user preferences persisted to a JSON file (theme, notification toggles, sidebar).
//!
//! Owns: `Prefs`, `SideFav`, `apply_appearance`, `COLOR_CHOICES`.
//! Entry points: `Prefs::default`, `apply_appearance`, `Prefs::notif_on`.
//! Depends on: `serde`, `ui::theme`.
use super::*;

/// Colour choices offered by the label / state colour pickers (hex without `#`).
pub const COLOR_CHOICES: [u32; 12] = [
    0xeb5757, 0xf2994a, 0xf2c94c, 0x4cb782, 0x26b5ce, 0x4ea7fc, 0x5f64d5, 0xbb87fc, 0xe5698d,
    0x95a2b3, 0x8a8f98, 0xc7a58c,
];

/// Hex string.
pub fn hex_string(c: u32) -> String {
    format!("#{c:06x}")
}

/// One favourite row of the sidebar (user-chosen shortcut; `folder` rows carry a caret).
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SideFav {
    pub name: String,
    pub icon: String,
    /// 0 = top level, 1 = nested under the previous folder.
    pub depth: u8,
    pub folder: bool,
    /// Short suffix shown at the right (e.g. `P.` for a project).
    pub suffix: String,
    /// Icon tint (rgb), if any.
    pub color: Option<u32>,
}

/// `Prefs` state.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Prefs {
    pub theme: String,
    pub font: String,
    pub notif: BTreeMap<String, bool>,
    /// Do-not-disturb until this unix ms (0 = off). The `dnd` notif switch is the indefinite variant.
    pub dnd_until: i64,
    /// Inbox unread shown as a small dot instead of the count.
    pub inbox_badge_dot: bool,
    /// Sidebar favourites; `None` = default (the first two projects), `Some(vec![])` hides the section.
    pub sidebar_favorites: Option<Vec<SideFav>>,
    /// Sidebar rows the user hid (`members`, `initiatives`, ...).
    pub sidebar_hidden: Vec<String>,
    pub agents: AgentPrefs,
    /// What the inbox's Priority tab holds.
    pub inbox_priority: crate::data::PriorityRule,
    /// ⌃⌥N starts a new issue from any app.
    pub global_new_issue: bool,
    /// Whether to be offered beta updates; `None` = only if this build is a beta.
    pub beta_updates: Option<bool>,
    /// "Send crash reports" (official builds); `None` = on, the default.
    pub crash_reports: Option<bool>,
}

/// Coding agents started from an issue, on this computer.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct AgentPrefs {
    pub claude: bool,
    pub codex: bool,
    /// The command of the tool last started.
    pub last: String,
    /// Standing instructions added to every prompt.
    pub instructions: String,
    /// Repository folder per team id.
    pub folders: BTreeMap<String, String>,
}

impl Default for AgentPrefs {
    fn default() -> Self {
        AgentPrefs {
            claude: true,
            codex: true,
            last: String::new(),
            instructions: String::new(),
            folders: BTreeMap::new(),
        }
    }
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            theme: "system".into(),
            font: "default".into(),
            notif: BTreeMap::new(),
            dnd_until: 0,
            inbox_badge_dot: false,
            sidebar_favorites: None,
            sidebar_hidden: vec![],
            agents: AgentPrefs::default(),
            inbox_priority: Default::default(),
            global_new_issue: false,
            beta_updates: None,
            crash_reports: None,
        }
    }
}

/// (key, default) of every notification switch.
pub const NOTIF_DEFAULTS: [(&str, bool); 14] = [
    ("desktop", false),
    // Which kinds of inbox notification raise an alert (`services::notify::KIND_KEYS`).
    ("notify_assigned", true),
    ("notify_mention", true),
    ("notify_status", true),
    ("notify_comment", true),
    ("notify_reaction", true),
    ("mobile", true),
    ("email", true),
    ("slack", false),
    ("changelog_sidebar", true),
    ("changelog_news", true),
    ("invite_accepted", true),
    ("privacy_updates", true),
    ("dpa", false),
];

impl Prefs {
    /// Whether updates include the betas.
    pub fn follows_betas(&self) -> bool {
        self.beta_updates
            .unwrap_or_else(|| crate::services::updater::is_beta(env!("CARGO_PKG_VERSION")))
    }

    /// Whether crash reports are sent: on unless turned off.
    pub fn sends_crash_reports(&self) -> bool {
        self.crash_reports.unwrap_or(true)
    }

    /// Notif on.
    pub fn notif_on(&self, key: &str) -> bool {
        self.notif.get(key).copied().unwrap_or_else(|| {
            NOTIF_DEFAULTS
                .iter()
                .find(|(k, _)| *k == key)
                .is_some_and(|(_, d)| *d)
        })
    }
}

/// Prefs path.
pub(crate) fn prefs_path() -> Option<std::path::PathBuf> {
    let p = std::env::var("TRACKLET_PROFILE").unwrap_or_else(|_| "default".into());
    crate::services::paths::config_root().map(|d| d.join(p).join("prefs.json"))
}

/// The preferences as last saved, when there are any.
pub(crate) fn saved_prefs() -> Option<Prefs> {
    let bytes = crate::platform::fs::read(prefs_path()?).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Drawing offscreen (a picture or a clip): the user's saved preferences stay out of it.
pub(crate) fn capturing() -> bool {
    std::env::args().any(|a| a == "--capture" || a == "--record")
}

/// Set the theme global from the preferences (system follows the OS appearance) and scale the
/// type tokens for the chosen font size.
pub fn apply_appearance(p: &Prefs, cx: &mut App) {
    let dark = match p.theme.as_str() {
        "light" => false,
        "dark" => true,
        _ => matches!(cx.window_appearance(), gpui::WindowAppearance::Dark),
    };
    let mut th = if dark { Theme::dark() } else { Theme::light() };
    let k = match p.font.as_str() {
        "small" => 12. / 13.,
        "large" => 15. / 13.,
        _ => 1.,
    };
    if k != 1. {
        let s = |v: gpui::Pixels| px(f32::from(v) * k);
        th.text.kbd = s(th.text.kbd);
        th.text.micro = s(th.text.micro);
        th.text.small = s(th.text.small);
        th.text.body = s(th.text.body);
        th.text.title = s(th.text.title);
        th.text.heading = s(th.text.heading);
    }
    ui::set_theme(th, cx);
}
