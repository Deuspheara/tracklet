/**
 * Everything that can be done to issues, once: the right-click menu, the command menu and the
 * keyboard all offer this list. Words and order are the desktop's.
 */
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import {
  Archive,
  ArrowUpRight,
  Bell,
  BellOff,
  Bot,
  Box,
  CalendarDays,
  Clipboard,
  Clock,
  Copy,
  CornerLeftUp,
  Diamond,
  Download,
  Layers,
  Link2,
  type LucideIcon,
  Plus,
  RefreshCw,
  Repeat,
  SignalHigh,
  Star,
  Tag,
  Target,
  Trash2,
  User,
  UserCheck,
  Workflow,
} from "lucide-react";
import { toast } from "sonner";
import { duplicateIssueMutation } from "@/api/generated/@tanstack/react-query.gen";
import { archive, useWrite } from "@/api/records";
import { capsOf } from "@/features/commands/keymap";
import { useFavorites, useToggleFavorite } from "@/features/favorites/store";
import { exportHref } from "@/features/insights/export";
import { COPY_FIELDS, useCopyIssue } from "@/features/issues/copy";
import { useSetSubscription } from "@/features/issues/subscription";
import { useIssueChanges } from "@/features/issues/use-bulk";
import { useShell } from "@/features/shell/shell-state";
import { record } from "@/features/undo/store";
import { useUndo } from "@/features/undo/use-undo";
import { useWorkspace } from "@/features/workspace/context";
import { invalidate } from "@/features/workspace/live";
import { RELATION_ACTIONS } from "./choices";
import { openPick } from "./pick-store";
import type { Pick, Subject } from "./types";

export interface IssueCommand {
  id: string;
  label: string;
  /** What the right-click menu calls it, when shorter. */
  menu?: string;
  icon: LucideIcon;
  /** As the help sheet writes them. */
  keys?: string[];
  /** A command that asks for a choice. */
  pick?: Pick;
  run: () => void;
  danger?: boolean;
}

/** The commands there are for a subject, in menu order. */
export function useIssueCommands() {
  const { id: ws, slug, directory, me } = useWorkspace();
  const client = useQueryClient();
  const navigate = useNavigate();
  const { createIssue } = useShell();
  const { change, trash } = useIssueChanges();
  const { write } = useWrite();
  const { revert } = useUndo();
  const favorites = useFavorites();
  const toggleFavorite = useToggleFavorite();
  const copy = useCopyIssue();
  const setSubscription = useSetSubscription();
  const duplicate = useMutation({
    ...duplicateIssueMutation(),
    onSuccess: (made) => {
      void invalidate(client, ws, new Set(["listIssues", "listProjects"]));
      toast.success(`Duplicated as ${made.identifier}`);
      void navigate({
        to: "/$slug/issue/$identifier",
        params: { slug, identifier: made.identifier },
      });
    },
  });
  const hasAgents = directory.users.some((u) => u.is_agent);

  return (subject: Subject): IssueCommand[] => {
    const { issues, own } = subject;
    const [first] = issues;
    if (!first) return [];
    const single = issues.length === 1;
    const oneTeam = issues.every((i) => i.team_id === first.team_id);
    const oneProject = issues.every((i) => i.project_id === first.project_id);
    const starred = favorites.some((f) => f.id === first.id);
    const found: (IssueCommand | false)[] = [];
    const ask = (pick: Pick, label: string, menu: string, icon: LucideIcon, keys?: string[]) => ({
      id: pick,
      label,
      menu,
      icon,
      keys,
      pick,
      run: () => openPick(pick, issues),
    });
    const archiveAll = () => {
      const ids = issues.map((i) => i.id);
      void write(...ids.map((id) => archive("issue", id))).then(() => {
        const what = single ? first.identifier : `${ids.length} issues`;
        const step = record(ws, { kind: "archive", what, ids });
        toast(`${what} archived`, { action: { label: "Undo", onClick: () => revert(step) } });
      });
    };

    // In the command menu's order.
    found.push(
      ask("assignee", "Assign to…", "Assign", User, capsOf("rows", "tracklet::PickAssignee")),
      !issues.every((i) => i.assignee_id === me) && {
        id: "assign-me",
        label: "Assign to me",
        icon: UserCheck,
        keys: ["I"],
        run: () => change(issues, { assignee_id: me }),
      },
      oneTeam &&
        ask("status", "Change status…", "Status", Workflow, capsOf("rows", "tracklet::PickStatus")),
      ask(
        "priority",
        "Change priority…",
        "Priority",
        SignalHigh,
        capsOf("rows", "tracklet::PickPriority"),
      ),
      oneTeam && ask("labels", "Add labels…", "Labels", Tag, capsOf("rows", "tracklet::PickLabel")),
      ask("project", "Set project…", "Add to project", Box),
      oneTeam && ask("cycle", "Set cycle…", "Cycle", RefreshCw),
      !!first.project_id && oneProject && ask("milestone", "Set milestone…", "Milestone", Diamond),
      hasAgents && ask("delegate", "Delegate to agent…", "Delegate to agent", Bot),
      ask("due", "Set due date…", "Set due date", CalendarDays, capsOf("rows", "issue::PickDue")),
      oneTeam &&
        ask(
          "estimate",
          "Set estimate…",
          "Set estimate",
          Target,
          subject.place === "issue"
            ? capsOf("issue", "issue::PickEstimate")
            : capsOf("rows", "issue::PickEstimate"),
        ),
      single && ask("parent", "Set parent issue…", "Set parent…", CornerLeftUp),
      issues.some((i) => i.parent_id) && {
        id: "remove-parent",
        label: "Remove parent",
        icon: CornerLeftUp,
        run: () => change(issues, { parent_id: null }),
      },
      single && {
        id: "sub-issue",
        label: "Add sub-issue",
        icon: Plus,
        keys: capsOf("rows", "issue::AddSubIssue"),
        run: () => createIssue({ teamId: first.team_id, parentId: first.id }),
      },
      single &&
        ask(
          "relation",
          "Add relation…",
          "Add relation…",
          Link2,
          capsOf("rows", "issue::AddRelation"),
        ),
      // Each relation by name, for the command menu.
      ...(single
        ? Object.entries(RELATION_ACTIONS).map(([pick, label]) =>
            ask(pick as Pick, label, label, Link2),
          )
        : []),
      single && {
        id: "duplicate",
        label: "Duplicate issue",
        menu: "Duplicate",
        icon: Copy,
        keys: capsOf("rows", "issue::DuplicateIssue"),
        run: own?.duplicate ?? (() => duplicate.mutate({ path: { ws, issue: first.id } })),
      },
      single && ask("reminder", "Remind me…", "Remind me", Clock),
      single && directory.teams.length > 1 && ask("team", "Move to team…", "Move to team…", Layers),
      single && ask("repeat", "Make recurring…", "Make recurring", Repeat),
      ...(single
        ? COPY_FIELDS.map(({ field, label }) => ({
            id: `copy-${field}`,
            label,
            icon: Clipboard,
            keys: {
              link: capsOf("global", "tracklet::CopyLink"),
              id: capsOf("rows", "issue::CopyIssueId"),
              branch: capsOf("global", "tracklet::CopyGitBranch"),
              title: undefined,
            }[field],
            run: () => copy(first, field),
          }))
        : []),
      subject.following !== true && {
        id: "subscribe",
        label: single ? "Subscribe to issue" : "Subscribe to issues",
        menu: "Subscribe",
        icon: Bell,
        run: () => void setSubscription(issues, true),
      },
      subject.following !== false && {
        id: "unsubscribe",
        label: single ? "Unsubscribe from issue" : "Unsubscribe from issues",
        menu: "Unsubscribe",
        icon: BellOff,
        run: () => void setSubscription(issues, false),
      },
      single && {
        id: "favorite",
        label: starred ? "Remove from favorites" : "Add to favorites",
        icon: Star,
        run: () =>
          toggleFavorite({
            kind: "issue",
            id: first.id,
            label: `${first.identifier} ${first.title}`,
          }),
      },
      single &&
        subject.place === "list" && {
          id: "open",
          label: "Open issue",
          icon: ArrowUpRight,
          keys: capsOf("rows", "tracklet::OpenIssue"),
          run: () =>
            void navigate({
              to: "/$slug/issue/$identifier",
              params: { slug, identifier: first.identifier },
            }),
        },
      {
        id: "archive",
        label: single ? "Archive issue" : "Archive issues",
        menu: "Archive",
        icon: Archive,
        keys: subject.place === "list" ? capsOf("rows", "tracklet::ArchiveSelected") : undefined,
        run: own?.archive ?? archiveAll,
      },
      {
        id: "export",
        label: single ? "Export as CSV" : "Export selected issues as CSV",
        menu: "Export as CSV…",
        icon: Download,
        run: () => {
          const link = document.createElement("a");
          link.href = exportHref(ws, { ids: issues.map((i) => i.id).join(",") });
          link.download = "";
          link.click();
        },
      },
      {
        id: "delete",
        label: single ? "Delete issue" : `Delete ${issues.length} issues`,
        menu: "Delete…",
        icon: Trash2,
        keys: capsOf("rows", "issue::DeleteIssue"),
        danger: true,
        run: own?.delete ?? (() => void trash(issues)),
      },
    );
    return found.filter((command) => command !== false);
  };
}
