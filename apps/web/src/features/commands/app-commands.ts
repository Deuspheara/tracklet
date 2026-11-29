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
  const open = (id: string, kind: SwitchKind, label: string, letter: string): Command => ({
    id,
    label,
    icon: { project: Box, cycle: RefreshCw, view: Layers, initiative: Target, workspace: Box }[
      kind
    ],
    bind: [`o ${letter}`],
    keys: ["O", letter.toUpperCase()],
    run: () => openSwitcher(kind),
  });

  const found: (Command | false)[] = [
    {
      id: "new",
      label: "Create new issue",
      icon: SquarePen,
      bind: ["c"],
      keys: ["C"],
      run: () => shell.createIssue(),
    },
    {
      id: "new-from-template",
      label: "Create issue from a template…",
      icon: LayoutTemplate,
      bind: ["Alt+KeyC"],
      keys: ["⌥", "C"],
      run: () => shell.createIssue({ template: true }),
    },
    {
      id: "search",
      label: "Search",
      icon: Search,
      bind: ["/"],
      keys: ["/"],
      run: () => void navigate({ to: "/$slug/search", params }),
    },
    {
      id: "inbox",
      label: "Go to inbox",
      icon: Inbox,
      bind: ["g i"],
      keys: ["G", "I"],
      run: () => void navigate({ to: "/$slug/inbox", params }),
    },
    {
      id: "mine",
      label: "Go to my issues",
      icon: Focus,
      bind: ["g m"],
      keys: ["G", "M"],
      run: () => void navigate({ to: "/$slug/my-issues", params }),
    },
    !!ofTeam && {
      id: "team",
      label: "Go to team issues",
      icon: Layers,
      bind: ["g v"],
      keys: ["G", "V"],
      run: () => void navigate({ to: "/$slug/team/$key", params: ofTeam }),
    },
    !!ofTeam && {
      id: "board",
      label: "Go to board",
      icon: LayoutGrid,
      bind: ["g b"],
      keys: ["G", "B"],
      run: () =>
        void navigate({
          to: "/$slug/team/$key",
          params: ofTeam,
          search: { display: boardDisplay(`/${slug}/team/${ofTeam.key}`) },
        }),
    },
    {
      id: "projects",
      label: "Go to projects",
      icon: Box,
      bind: ["g p"],
      keys: ["G", "P"],
      run: () => void navigate({ to: "/$slug/projects", params }),
    },
    {
      id: "initiatives",
      label: "Go to initiatives",
      icon: Target,
      bind: ["g n"],
      keys: ["G", "N"],
      run: () => void navigate({ to: "/$slug/initiatives", params }),
    },
    {
      id: "all-cycles",
      label: "Go to all cycles",
      icon: RefreshCw,
      run: () => void navigate({ to: "/$slug/cycles", params }),
    },
    !!ofTeam && {
      id: "cycles",
      label: "Go to cycles",
      icon: RefreshCw,
      bind: ["g c"],
      keys: ["G", "C"],
      run: () => void navigate({ to: "/$slug/team/$key/cycles", params: ofTeam }),
    },
    {
      id: "views",
      label: "Go to views",
      icon: Layers,
      bind: ["g w"],
      keys: ["G", "W"],
      run: () => void navigate({ to: "/$slug/views", params }),
    },
    !!ofTeam && {
      id: "archive",
      label: "Go to archive",
      icon: Archive,
      bind: ["g x"],
      keys: ["G", "X"],
      run: () => void navigate({ to: "/$slug/team/$key/archive", params: ofTeam }),
    },
    !!ofTeam && {
      id: "triage",
      label: "Go to triage",
      icon: Inbox,
      bind: ["g t"],
      keys: ["G", "T"],
      run: () => void navigate({ to: "/$slug/team/$key/triage", params: ofTeam }),
    },
    {
      id: "documents",
      label: "Go to documents",
      icon: FileText,
      bind: ["g d"],
      keys: ["G", "D"],
      run: () => void navigate({ to: "/$slug/documents", params }),
    },
    {
      id: "drafts",
      label: "Go to drafts",
      icon: SquarePen,
      run: () => void navigate({ to: "/$slug/drafts", params }),
    },
    {
      id: "pulse",
      label: "Go to pulse",
      icon: Activity,
      run: () => void navigate({ to: "/$slug/pulse", params }),
    },
    {
      id: "dashboards",
      label: "Go to dashboards",
      icon: LayoutDashboard,
      run: () => void navigate({ to: "/$slug/dashboards", params }),
    },
    {
      id: "members",
      label: "Go to members",
      icon: Users,
      run: () => void navigate({ to: "/$slug/settings/members", params }),
    },
    {
      id: "settings",
      label: "Open settings",
      icon: Settings,
      bind: ["g s"],
      keys: ["G", "S"],
      run: () => void navigate({ to: "/$slug/settings/preferences", params }),
    },
    open("open-project", "project", "Open project…", "p"),
    open("open-cycle", "cycle", "Open cycle…", "c"),
    open("open-view", "view", "Open view…", "v"),
    open("open-initiative", "initiative", "Open initiative…", "i"),
    ...directory.teams.map((t) => ({
      id: `team-${t.id}`,
      label: `Go to ${t.name} issues`,
      icon: Layers,
      run: () => void navigate({ to: "/$slug/team/$key", params: { slug, key: t.key } }),
    })),
    {
      id: "new-initiative",
      label: "New initiative…",
      icon: Target,
      run: () => void navigate({ to: "/$slug/initiatives", params, search: { new: true } }),
    },
    {
      id: "new-document",
      label: "New document",
      icon: FileText,
      run: () => void createDocument(),
    },
    {
      id: "import",
      label: "Import issues from CSV…",
      icon: Download,
      run: () => void navigate({ to: "/$slug/settings/import", params }),
    },
    {
      id: "copy-page",
      label: "Copy link to this page",
      icon: Link2,
      bind: ["$mod+Alt+KeyL"],
      keys: ["⌘", "⌥", "L"],
      // With an issue in front of you, the same keys copy its link instead.
      run: () => currentSubject() || copyText(window.location.href, "Link copied"),
    },
    { id: "undo", label: "Undo", icon: Undo2, keys: ["⌘", "Z"], run: undo },
    { id: "redo", label: "Redo", icon: Redo2, keys: ["⇧", "⌘", "Z"], run: redo },
    {
      id: "sidebar",
      label: "Toggle sidebar",
      icon: PanelLeft,
      bind: ["["],
      keys: ["["],
      run: () => shell.toggleSidebar(),
    },
    {
      id: "theme",
      label: "Toggle theme",
      icon: Moon,
      bind: ["$mod+Shift+KeyL"],
      keys: ["⌘", "⇧", "L"],
      run: () => setTheme(currentTheme() === "dark" ? "light" : "dark"),
    },
    { id: "dark", label: "Switch to dark theme", icon: Moon, run: () => setTheme("dark") },
    { id: "light", label: "Switch to light theme", icon: Sun, run: () => setTheme("light") },
    {
      id: "help",
      label: "Keyboard shortcuts",
      icon: Keyboard,
      // Most layouts need Shift for the question mark, some do not.
      bind: ["?", "Shift+?", "$mod+/"],
      keys: ["?"],
      run: () => shell.openHelp(),
    },
    {
      id: "palette",
      label: "Command menu",
      // The second is the desktop's key for an issue's menu, which this menu is here.
      bind: ["$mod+k", "$mod+Period"],
      anytime: true,
      hidden: true,
      run: () => shell.openPalette(),
    },
    {
      id: "switch-workspace",
      label: "Switch workspace…",
      icon: Building2,
      bind: ["$mod+Alt+KeyW"],
      keys: ["⌘", "⌥", "W"],
      run: () => openSwitcher("workspace"),
    },
    {
      id: "new-workspace",
      label: "Create workspace…",
      icon: Building2,
      run: () => void navigate({ to: "/new-workspace" }),
    },
    { id: "sign-out", label: "Log out", icon: LogOut, run: () => signOut() },
  ];
  return found.filter((c) => c !== false);
}
