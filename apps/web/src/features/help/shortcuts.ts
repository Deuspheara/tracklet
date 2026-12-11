import { capsOf } from "@/features/commands/keymap";
import { t } from "@/i18n";

/** Every key the app answers to, as the help sheet lists them. */
export const SHORTCUTS: [section: string, keys: [string[], string][]][] = [
  [
    t("help.anywhere"),
    [
      [capsOf("global", "tracklet::OpenPalette"), t("commands.menu")],
      [capsOf("list", "tracklet::CreateIssue"), t("help.newIssue")],
      [capsOf("list", "tracklet::OpenSearch"), t("nav.search")],
      [capsOf("app", "tracklet::ToggleSidebar"), t("help.sidebar")],
      [capsOf("list", "tracklet::CreateFromTemplate"), t("help.fromTemplate")],
      [capsOf("global", "tracklet::ToggleTheme"), t("help.theme")],
      [capsOf("global", "tracklet::OpenWorkspaceSwitcher"), t("commands.switcher.workspace")],
      [capsOf("app", "tracklet::Undo"), t("help.undo")],
      [["⇧", "⌘", "Z"], t("help.redo")],
      [capsOf("app", "tracklet::OpenHelp"), t("help.thisList")],
    ],
  ],
  [
    t("help.goTo"),
    [
      [capsOf("list", "tracklet::GoInbox"), t("nav.inbox")],
      [capsOf("list", "tracklet::GoMyIssues"), t("nav.myIssues")],
      [capsOf("list", "tracklet::GoTeam"), t("help.teamIssues")],
      [capsOf("list", "tracklet::GoBoard"), t("view.board")],
      [capsOf("list", "tracklet::GoProjects"), t("nav.projects")],
      [capsOf("list", "tracklet::GoInitiatives"), t("nav.initiatives")],
      [capsOf("list", "tracklet::GoCycles"), t("nav.cycles")],
      [capsOf("list", "tracklet::GoViews"), t("nav.views")],
      [capsOf("list", "tracklet::GoArchive"), t("team.archive")],
      [capsOf("list", "tracklet::GoTriage"), t("nav.triage")],
      [["G", "D"], t("nav.documents")],
      [capsOf("list", "settings::GoSettings"), t("nav.settings")],
      [capsOf("list", "tracklet::OpenProjectSwitcher"), t("help.openProject")],
      [capsOf("list", "tracklet::OpenCycleSwitcher"), t("help.openCycle")],
      [capsOf("list", "tracklet::OpenViewSwitcher"), t("help.openView")],
      [capsOf("list", "tracklet::OpenInitiativeSwitcher"), t("help.openInitiative")],
      [capsOf("list", "tracklet::PrevSibling"), t("help.previous")],
      [capsOf("list", "tracklet::NextSibling"), t("help.next")],
    ],
  ],
  [
    t("help.inList"),
    [
      [capsOf("rows", "tracklet::SelectNext"), t("help.nextIssue")],
      [capsOf("rows", "tracklet::SelectPrev"), t("help.previousIssue")],
      [capsOf("rows", "tracklet::OpenIssue"), t("help.open")],
      [capsOf("rows", "fx::TogglePeek"), t("help.peek")],
      [capsOf("rows", "tracklet::ToggleSelect"), t("help.select")],
      [capsOf("list", "fx::OpenFilter"), t("help.filter")],
      [capsOf("list", "fx::OpenDisplay"), t("help.display")],
      [capsOf("list", "fx::ClearFilters"), t("help.clearFilters")],
      [capsOf("list", "tracklet::ToggleListBoard"), t("help.listOrBoard")],
      [capsOf("app", "insights::ToggleInsights"), t("help.insights")],
      [capsOf("listRows", "list::CollapseGroup"), t("help.fold")],
      [capsOf("listRows", "list::ExpandGroup"), t("help.unfold")],
      [capsOf("listRows", "list::ExtendSelectionDown"), t("help.selectOn")],
      [capsOf("allRows", "list::SelectAllIssues"), t("help.selectAll")],
      [capsOf("rows", "tracklet::ClearSelection"), t("help.clearSelection")],
    ],
  ],
  [
    t("help.onIssue"),
    [
      [capsOf("rows", "issue::OpenIssueMenu"), t("help.everything")],
      [capsOf("rows", "tracklet::PickStatus"), t("field.status")],
      [capsOf("rows", "tracklet::PickPriority"), t("field.priority")],
      [capsOf("rows", "tracklet::PickAssignee"), t("issue.assignee")],
      [["I"], t("help.assignMe")],
      [capsOf("rows", "tracklet::PickLabel"), t("nav.labels")],
      [capsOf("rows", "issue::PickDue"), t("issue.dueDate")],
      [capsOf("rows", "issue::PickEstimate"), t("help.estimate")],
      [capsOf("rows", "tracklet::ArchiveSelected"), t("help.archive")],
      [capsOf("rows", "issue::AddRelation"), t("help.addRelation")],
      [capsOf("rows", "issue::AddSubIssue"), t("help.addSubIssue")],
      [capsOf("rows", "issue::DuplicateIssue"), t("cmd.duplicate")],
      [capsOf("rows", "issue::DeleteIssue"), t("common.delete")],
      [capsOf("rows", "issue::CopyIssueId"), t("help.copyId")],
      [capsOf("global", "tracklet::CopyGitBranch"), t("help.copyBranch")],
      [capsOf("global", "tracklet::CopyLink"), t("help.copyLink")],
    ],
  ],
  [
    t("help.onBoard"),
    [
      [
        [...capsOf("board", "board::ColumnLeft"), ...capsOf("board", "board::ColumnRight")],
        t("help.column"),
      ],
      [
        [
          ...capsOf("board", "board::MoveCardLeft"),
          ...capsOf("board", "board::MoveCardRight").slice(1),
        ],
        t("help.moveAcross"),
      ],
      [
        [
          ...capsOf("board", "board::MoveCardUp"),
          ...capsOf("board", "board::MoveCardDown").slice(1),
        ],
        t("help.moveUpDown"),
      ],
    ],
  ],
  [
    t("nav.triage"),
    [
      [capsOf("triage", "tracklet::TriageAccept"), t("help.accept")],
      [capsOf("triage", "tracklet::TriageDecline"), t("help.decline")],
      [capsOf("triage", "tracklet::TriageDuplicate"), t("help.markDuplicate")],
      [capsOf("triage", "tracklet::TriageSnooze"), t("help.snooze")],
    ],
  ],
  [
    t("nav.inbox"),
    [
      [capsOf("inbox", "tracklet::InboxToggleUnread"), t("help.read")],
      [capsOf("inbox", "tracklet::InboxSnooze"), t("help.snooze")],
      [capsOf("inbox", "tracklet::InboxDelete"), t("help.deleteNotification")],
    ],
  ],
  [
    t("nav.myIssues"),
    [
      [
        [...capsOf("myIssues", "tracklet::MyTab1"), "–", ...capsOf("myIssues", "tracklet::MyTab4")],
        t("help.myTabs"),
      ],
    ],
  ],
  [
    t("help.writing"),
    [
      [["⌘", "↵"], t("help.send")],
      [["@"], t("help.mention")],
      [["/"], t("help.insert")],
    ],
  ],
];
