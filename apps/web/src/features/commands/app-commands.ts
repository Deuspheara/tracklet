/** What can be done from anywhere: going somewhere, making something, changing the look. */

import { useNavigate, useParams } from "@tanstack/react-router";
import {
  Activity,
  Archive,
  Box,
  Building2,
  Download,
  FileText,
  Focus,
  Inbox,
  Keyboard,
  Layers,
  LayoutDashboard,
  LayoutGrid,
  LayoutTemplate,
  Link2,
  LogOut,
  Moon,
  PanelLeft,
  Redo2,
  RefreshCw,
  Search,
  Settings,
  SquarePen,
  Sun,
  Target,
  Undo2,
  Users,
} from "lucide-react";
import { copyText } from "@/components/tracklet/form";
import { useDocumentCreation } from "@/features/documents/queries";
import { currentSubject } from "@/features/issue-commands/subject";
import { boardDisplay } from "@/features/issues/display/use-display";
import { useSignOut } from "@/features/session/session";
import type { Shell } from "@/features/shell/shell-state";
import { currentTheme, setTheme } from "@/features/theme/theme";
import { useUndo } from "@/features/undo/use-undo";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { bindOf, capsOf, shortcut } from "./keymap";
import { openSwitcher, type SwitchKind } from "./switcher-store";
import type { Command } from "./types";

export function useAppCommands(shell: Shell): Command[] {
  const { slug, directory, lookups, me } = useWorkspace();
  const navigate = useNavigate();
  const { key } = useParams({ strict: false });
  const { undo, redo } = useUndo();
  const signOut = useSignOut();
  const createDocument = useDocumentCreation();
  const params = { slug };
  // "The team" is the page's, else the first of yours.
  const team =
    (key ? lookups.teamsByKey.get(key.toUpperCase()) : undefined) ??
    directory.teams.find((t) => t.member_ids.includes(me)) ??
    directory.teams[0];
  const ofTeam = team ? { slug, key: team.key } : null;
  const open = (
    id: string,
    kind: SwitchKind,
    label: string,
    action: `tracklet::Open${Capitalize<Exclude<SwitchKind, "workspace">>}Switcher`,
  ): Command => ({
    id,
    label,
    icon: { project: Box, cycle: RefreshCw, view: Layers, initiative: Target, workspace: Box }[
      kind
    ],
    ...shortcut("list", action),
    run: () => openSwitcher(kind),
  });

  const found: (Command | false)[] = [
    {
      id: "new",
      label: t("commands.createIssue"),
      icon: SquarePen,
      ...shortcut("list", "tracklet::CreateIssue"),
      run: () => shell.createIssue(),
    },
    {
      id: "new-from-template",
      label: t("commands.createFromTemplate"),
      icon: LayoutTemplate,
      ...shortcut("list", "tracklet::CreateFromTemplate"),
      run: () => shell.createIssue({ template: true }),
    },
    {
      id: "search",
      label: t("nav.search"),
      icon: Search,
      ...shortcut("list", "tracklet::OpenSearch"),
      run: () => void navigate({ to: "/$slug/search", params }),
    },
    {
      id: "inbox",
      label: t("commands.goInbox"),
      icon: Inbox,
      ...shortcut("list", "tracklet::GoInbox"),
      run: () => void navigate({ to: "/$slug/inbox", params }),
    },
    {
      id: "mine",
      label: t("commands.goMyIssues"),
      icon: Focus,
      ...shortcut("list", "tracklet::GoMyIssues"),
      run: () => void navigate({ to: "/$slug/my-issues", params }),
    },
    !!ofTeam && {
      id: "team",
      label: t("commands.goTeamIssues"),
      icon: Layers,
      ...shortcut("list", "tracklet::GoTeam"),
      run: () => void navigate({ to: "/$slug/team/$key", params: ofTeam }),
    },
    !!ofTeam && {
      id: "board",
      label: t("commands.goBoard"),
      icon: LayoutGrid,
      ...shortcut("list", "tracklet::GoBoard"),
      run: () =>
        void navigate({
          to: "/$slug/team/$key",
          params: ofTeam,
          search: { display: boardDisplay(`/${slug}/team/${ofTeam.key}`) },
        }),
    },
    {
      id: "projects",
      label: t("commands.goProjects"),
      icon: Box,
      ...shortcut("list", "tracklet::GoProjects"),
      run: () => void navigate({ to: "/$slug/projects", params }),
    },
    {
      id: "initiatives",
      label: t("commands.goInitiatives"),
      icon: Target,
      ...shortcut("list", "tracklet::GoInitiatives"),
      run: () => void navigate({ to: "/$slug/initiatives", params }),
    },
    {
      id: "all-cycles",
      label: t("commands.goAllCycles"),
      icon: RefreshCw,
      run: () => void navigate({ to: "/$slug/cycles", params }),
    },
    !!ofTeam && {
      id: "cycles",
      label: t("commands.goCycles"),
      icon: RefreshCw,
      ...shortcut("list", "tracklet::GoCycles"),
      run: () => void navigate({ to: "/$slug/team/$key/cycles", params: ofTeam }),
    },
    {
      id: "views",
      label: t("commands.goViews"),
      icon: Layers,
      ...shortcut("list", "tracklet::GoViews"),
      run: () => void navigate({ to: "/$slug/views", params }),
    },
    !!ofTeam && {
      id: "archive",
      label: t("commands.goArchive"),
      icon: Archive,
      ...shortcut("list", "tracklet::GoArchive"),
      run: () => void navigate({ to: "/$slug/team/$key/archive", params: ofTeam }),
    },
    !!ofTeam && {
      id: "triage",
      label: t("commands.goTriage"),
      icon: Inbox,
      ...shortcut("list", "tracklet::GoTriage"),
      run: () => void navigate({ to: "/$slug/team/$key/triage", params: ofTeam }),
    },
    {
      id: "documents",
      label: t("commands.goDocuments"),
      icon: FileText,
      bind: ["g d"],
      keys: ["G", "D"],
      run: () => void navigate({ to: "/$slug/documents", params }),
    },
    {
      id: "drafts",
      label: t("commands.goDrafts"),
      icon: SquarePen,
      run: () => void navigate({ to: "/$slug/drafts", params }),
    },
    {
      id: "pulse",
      label: t("commands.goPulse"),
      icon: Activity,
      run: () => void navigate({ to: "/$slug/pulse", params }),
    },
    {
      id: "dashboards",
      label: t("commands.goDashboards"),
      icon: LayoutDashboard,
      run: () => void navigate({ to: "/$slug/dashboards", params }),
    },
    {
      id: "members",
      label: t("commands.goMembers"),
      icon: Users,
      run: () => void navigate({ to: "/$slug/settings/members", params }),
    },
    {
      id: "settings",
      label: t("commands.openSettings"),
      icon: Settings,
      ...shortcut("list", "settings::GoSettings"),
      run: () => void navigate({ to: "/$slug/settings/preferences", params }),
    },
    open("open-project", "project", t("commands.openProject"), "tracklet::OpenProjectSwitcher"),
    open("open-cycle", "cycle", t("commands.openCycle"), "tracklet::OpenCycleSwitcher"),
    open("open-view", "view", t("commands.openView"), "tracklet::OpenViewSwitcher"),
    open(
      "open-initiative",
      "initiative",
      t("commands.openInitiative"),
      "tracklet::OpenInitiativeSwitcher",
    ),
    ...directory.teams.map((each) => ({
      id: `team-${each.id}`,
      label: t("commands.goTeam", { team: each.name }),
      icon: Layers,
      run: () => void navigate({ to: "/$slug/team/$key", params: { slug, key: each.key } }),
    })),
    {
      id: "new-initiative",
      label: t("commands.newInitiative"),
      icon: Target,
      run: () => void navigate({ to: "/$slug/initiatives", params, search: { new: true } }),
    },
    {
      id: "new-document",
      label: t("commands.newDocument"),
      icon: FileText,
      run: () => void createDocument(),
    },
    {
      id: "import",
      label: t("commands.importCsv"),
      icon: Download,
      run: () => void navigate({ to: "/$slug/settings/import", params }),
    },
    {
      id: "copy-page",
      label: t("commands.copyPageLink"),
      icon: Link2,
      ...shortcut("global", "tracklet::CopyLink"),
      // With an issue in front of you, the same keys copy its link instead.
      run: () => currentSubject() || copyText(window.location.href, t("copy.link")),
    },
    {
      id: "undo",
      label: t("common.undo"),
      icon: Undo2,
      keys: capsOf("app", "tracklet::Undo"),
      run: undo,
    },
    { id: "redo", label: t("commands.redo"), icon: Redo2, keys: ["⇧", "⌘", "Z"], run: redo },
    {
      id: "sidebar",
      label: t("header.toggleSidebar"),
      icon: PanelLeft,
      keys: capsOf("app", "tracklet::ToggleSidebar"),
      bind: [...shortcut("app", "tracklet::ToggleSidebar").bind, "$mod+b"],
      run: () => shell.toggleSidebar(),
    },
    {
      id: "theme",
      label: t("commands.toggleTheme"),
      icon: Moon,
      ...shortcut("global", "tracklet::ToggleTheme"),
      run: () => setTheme(currentTheme() === "dark" ? "light" : "dark"),
    },
    { id: "dark", label: t("commands.darkTheme"), icon: Moon, run: () => setTheme("dark") },
    { id: "light", label: t("commands.lightTheme"), icon: Sun, run: () => setTheme("light") },
    {
      id: "help",
      label: t("nav.shortcuts"),
      icon: Keyboard,
      // Most layouts need Shift for the question mark, some do not.
      bind: [
        ...shortcut("app", "tracklet::OpenHelp").bind,
        ...shortcut("global", "tracklet::OpenHelp").bind,
      ],
      keys: capsOf("app", "tracklet::OpenHelp"),
      run: () => shell.openHelp(),
    },
    {
      id: "palette",
      label: t("commands.menu"),
      // The second is the desktop's key for an issue's menu, which this menu is here.
      bind: [bindOf("global", "tracklet::OpenPalette"), bindOf("rows", "issue::OpenIssueMenu")],
      anytime: true,
      hidden: true,
      run: () => shell.openPalette(),
    },
    {
      id: "switch-workspace",
      label: t("commands.switchWorkspace"),
      icon: Building2,
      ...shortcut("global", "tracklet::OpenWorkspaceSwitcher"),
      run: () => openSwitcher("workspace"),
    },
    {
      id: "new-workspace",
      label: t("commands.createWorkspace"),
      icon: Building2,
      run: () => void navigate({ to: "/new-workspace" }),
    },
    { id: "sign-out", label: t("commands.logOut"), icon: LogOut, run: () => signOut() },
  ];
  return found.filter((c) => c !== false);
}
