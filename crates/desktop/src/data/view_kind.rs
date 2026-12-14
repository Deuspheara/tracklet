//! The top-level `View` enum (which page is showing) and `SettingsPage`.
//! Owns: navigation targets only. Entry points: `View`, `SettingsPage`.
use uuid::Uuid;

/// Which top-level page is showing.
#[derive(Clone, PartialEq, Debug)]
pub enum View {
    MyIssues,
    Inbox,
    Team(Uuid),
    Board(Uuid),
    /// Every project of the workspace.
    Projects,
    /// Cycles of every team.
    Cycles,
    /// Saved views: workspace, team and personal.
    Views,
    /// The projects of one team.
    TeamProjects(Uuid),
    /// The cycles of one team.
    TeamCycles(Uuid),
    /// The saved views of one team.
    TeamViews(Uuid),
    Project(Uuid),
    /// Every initiative of the workspace.
    Initiatives,
    Initiative(Uuid),
    Cycle(Uuid),
    Saved(Uuid),
    Gallery,
    Settings(SettingsPage),
    /// Global search page (`screens/search/`).
    Search,
    /// A team's archived and recently deleted issues.
    Archive(Uuid),
    /// The issues waiting to be accepted into a team.
    Triage(Uuid),
    /// Documents: every one, or one team's.
    Documents(Option<Uuid>),
    Document(Uuid),
    /// Saved drafts of new issues.
    Drafts,
    /// Chatting with the agent: a new chat, or the one named.
    Agent(Option<Uuid>),
    /// Project and initiative updates, newest first.
    Pulse,
    Dashboards,
    Dashboard(Uuid),
}

impl View {
    /// The team a team page belongs to (issues, board, projects, cycles, views).
    pub fn team(&self) -> Option<Uuid> {
        match self {
            View::Team(t)
            | View::Board(t)
            | View::TeamProjects(t)
            | View::TeamCycles(t)
            | View::TeamViews(t)
            | View::Archive(t)
            | View::Triage(t)
            | View::Documents(Some(t)) => Some(*t),
            _ => None,
        }
    }
}

/// Pages of the settings area (left nav of `screens/settings/`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingsPage {
    Preferences,
    Profile,
    /// The plan and the credits left, read only; buying is on the web.
    Subscription,
    Notifications,
    /// How to reach this server from a coding tool over MCP.
    Connect,
    /// What agents ask to do and did, and the workspace's rules for them.
    AgentActions,
    Labels,
    Templates,
    Workspace,
    Teams,
    Members,
    Tokens,
    /// Every connector the server knows, and one connector's screen (ADR 0030).
    Connections,
    Github,
    Webhooks,
    /// Apps the person connected by OAuth, and disconnecting one.
    ConnectedApps,
}
