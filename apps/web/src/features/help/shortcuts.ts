import { capsOf } from "@/features/commands/keymap";

/** Every key the app answers to, as the help sheet lists them. */
export const SHORTCUTS: [section: string, keys: [string[], string][]][] = [
  [
    "Anywhere",
    [
      [capsOf("global", "tracklet::OpenPalette"), "Command menu"],
      [capsOf("list", "tracklet::CreateIssue"), "New issue"],
      [capsOf("list", "tracklet::OpenSearch"), "Search"],
      [capsOf("app", "tracklet::ToggleSidebar"), "Show or hide the sidebar"],
      [capsOf("list", "tracklet::CreateFromTemplate"), "New issue from a template"],
      [capsOf("global", "tracklet::ToggleTheme"), "Dark or light"],
      [capsOf("global", "tracklet::OpenWorkspaceSwitcher"), "Switch workspace"],
      [capsOf("app", "tracklet::Undo"), "Undo a change to issues"],
      [["⇧", "⌘", "Z"], "Redo it"],
      [capsOf("app", "tracklet::OpenHelp"), "This list"],
    ],
  ],
  [
    "Go to",
    [
      [capsOf("list", "tracklet::GoInbox"), "Inbox"],
      [capsOf("list", "tracklet::GoMyIssues"), "My issues"],
      [capsOf("list", "tracklet::GoTeam"), "Team issues"],
      [capsOf("list", "tracklet::GoBoard"), "Board"],
      [capsOf("list", "tracklet::GoProjects"), "Projects"],
      [capsOf("list", "tracklet::GoInitiatives"), "Initiatives"],
      [capsOf("list", "tracklet::GoCycles"), "Cycles"],
      [capsOf("list", "tracklet::GoViews"), "Views"],
      [capsOf("list", "tracklet::GoArchive"), "Archive"],
      [capsOf("list", "tracklet::GoTriage"), "Triage"],
      [["G", "D"], "Documents"],
      [capsOf("list", "settings::GoSettings"), "Settings"],
      [capsOf("list", "tracklet::OpenProjectSwitcher"), "Open a project"],
      [capsOf("list", "tracklet::OpenCycleSwitcher"), "Open a cycle"],
      [capsOf("list", "tracklet::OpenViewSwitcher"), "Open a view"],
      [capsOf("list", "tracklet::OpenInitiativeSwitcher"), "Open an initiative"],
      [
        capsOf("list", "tracklet::PrevSibling"),
        "Previous issue, project, cycle, view or initiative",
      ],
      [capsOf("list", "tracklet::NextSibling"), "Next one"],
    ],
  ],
  [
    "In a list",
    [
      [capsOf("rows", "tracklet::SelectNext"), "Next issue"],
      [capsOf("rows", "tracklet::SelectPrev"), "Previous issue"],
      [capsOf("rows", "tracklet::OpenIssue"), "Open"],
      [capsOf("rows", "fx::TogglePeek"), "Peek"],
      [capsOf("rows", "tracklet::ToggleSelect"), "Select"],
      [capsOf("list", "fx::OpenFilter"), "Filter"],
      [capsOf("list", "fx::OpenDisplay"), "Display options"],
      [capsOf("list", "fx::ClearFilters"), "Clear filters"],
      [capsOf("list", "tracklet::ToggleListBoard"), "List or board"],
      [capsOf("app", "insights::ToggleInsights"), "Insights"],
      [capsOf("listRows", "list::CollapseGroup"), "Fold the group"],
      [capsOf("listRows", "list::ExpandGroup"), "Unfold it"],
      [capsOf("listRows", "list::ExtendSelectionDown"), "Select on"],
      [capsOf("allRows", "list::SelectAllIssues"), "Select all"],
      [capsOf("rows", "tracklet::ClearSelection"), "Close or clear the selection"],
    ],
  ],
  [
    "The issue in front of you",
    [
      [capsOf("rows", "issue::OpenIssueMenu"), "Everything that can be done to it"],
      [capsOf("rows", "tracklet::PickStatus"), "Status"],
      [capsOf("rows", "tracklet::PickPriority"), "Priority"],
      [capsOf("rows", "tracklet::PickAssignee"), "Assignee"],
      [["I"], "Assign to me"],
      [capsOf("rows", "tracklet::PickLabel"), "Labels"],
      [capsOf("rows", "issue::PickDue"), "Due date"],
      [capsOf("rows", "issue::PickEstimate"), "Estimate (E on its page)"],
      [capsOf("rows", "tracklet::ArchiveSelected"), "Archive, in a list"],
      [capsOf("rows", "issue::AddRelation"), "Add a relation"],
      [capsOf("rows", "issue::AddSubIssue"), "Add a sub-issue"],
      [capsOf("rows", "issue::DuplicateIssue"), "Duplicate"],
      [capsOf("rows", "issue::DeleteIssue"), "Delete"],
      [capsOf("rows", "issue::CopyIssueId"), "Copy its ID"],
      [capsOf("global", "tracklet::CopyGitBranch"), "Copy its git branch name"],
      [capsOf("global", "tracklet::CopyLink"), "Copy its link"],
    ],
  ],
  [
    "On a board",
    [
      [
        [...capsOf("board", "board::ColumnLeft"), ...capsOf("board", "board::ColumnRight")],
        "Column to the left or right",
      ],
      [
        [
          ...capsOf("board", "board::MoveCardLeft"),
          ...capsOf("board", "board::MoveCardRight").slice(1),
        ],
        "Move the card across",
      ],
      [
        [
          ...capsOf("board", "board::MoveCardUp"),
          ...capsOf("board", "board::MoveCardDown").slice(1),
        ],
        "Move it up or down",
      ],
    ],
  ],
  [
    "Triage",
    [
      [capsOf("triage", "tracklet::TriageAccept"), "Accept"],
      [capsOf("triage", "tracklet::TriageDecline"), "Decline"],
      [capsOf("triage", "tracklet::TriageDuplicate"), "Mark as duplicate"],
      [capsOf("triage", "tracklet::TriageSnooze"), "Snooze"],
    ],
  ],
  [
    "Inbox",
    [
      [capsOf("inbox", "tracklet::InboxToggleUnread"), "Read or unread"],
      [capsOf("inbox", "tracklet::InboxSnooze"), "Snooze"],
      [capsOf("inbox", "tracklet::InboxDelete"), "Delete the notification"],
    ],
  ],
  [
    "My issues",
    [
      [
        [...capsOf("myIssues", "tracklet::MyTab1"), "–", ...capsOf("myIssues", "tracklet::MyTab4")],
        "Assigned, created, subscribed, activity",
      ],
    ],
  ],
  [
    "Writing",
    [
      [["⌘", "↵"], "Send or save"],
      [["@"], "Mention"],
      [["/"], "Insert a block"],
    ],
  ],
];
