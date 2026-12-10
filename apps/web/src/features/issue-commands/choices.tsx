/** What each choice offers for the issues at hand, and what choosing does. */

import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useNavigate, useRouterState } from "@tanstack/react-router";
import { CalendarDays, Clock, Diamond, Layers, Link2, Repeat, Target } from "lucide-react";
import { toast } from "sonner";
import type { IssuePatch, IssueSummary } from "@/api/generated";
import { moveIssueMutation, repeatIssueMutation } from "@/api/generated/@tanstack/react-query.gen";
import { put, remove, useRecords, useWrite } from "@/api/records";
import { patched } from "@/features/issues/patch";
import {
  assigneeOptions,
  cycleOptions,
  delegateOptions,
  labelOptions,
  NONE,
  priorityOptions,
  projectOptions,
  statusOptions,
} from "@/features/issues/pickers/options";
import type { Option } from "@/features/issues/pickers/picker";
import { useIssueChanges } from "@/features/issues/use-bulk";
import { useWorkspace } from "@/features/workspace/context";
import { staleReads } from "@/features/workspace/invalidation";
import { invalidate } from "@/features/workspace/live";
import { t } from "@/i18n";
import { formatDay, today } from "@/lib/dates";
import { estimateChoices, estimateLabel, FIBONACCI } from "@/lib/estimates";
import { parseDate } from "@/lib/parse-date";
import { cadence } from "@/lib/recurrence";
import { reminderChoices } from "@/lib/reminders";
import { openPick } from "./pick-store";
import type { ListPick, RelationPick } from "./types";

export interface Choices {
  title: string;
  placeholder: string;
  options: Option[];
  selected: string[];
  /** Stays open and toggles. */
  multiple?: boolean;
  freeText?: (query: string) => Option | null;
  /** Returns the issues as they will be, for a menu that stays open. */
  choose: (id: string) => IssueSummary[] | undefined;
}

export const RELATION_ACTIONS: Record<RelationPick, string> = {
  blocked_by: t("relation.markBlockedBy"),
  blocks: t("relation.markBlocking"),
  related: t("relation.addRelated"),
  duplicate_of: t("relation.markDuplicate"),
};

/** `[unit, every]`, as the desktop offers them. */
const CADENCES: [number, number][] = [
  [0, 1],
  [1, 1],
  [1, 2],
  [2, 1],
  [2, 3],
  [2, 6],
  [3, 1],
];

/** What a move writes again: the issue, its relations and what hangs off it. */
const MOVED = [
  "issue",
  "issue_relation",
  "issue_milestone",
  "issue_history",
  "comment",
  "reaction",
  "attachment",
  "git_link",
  "external_link",
];

/** The words `parseDate` reads; they are shown translated. */
const DUE_WORDS = ["today", "tomorrow", "next week", "next month"] as const;

const dueName = (word: (typeof DUE_WORDS)[number]) =>
  ({
    today: t("due.today"),
    tomorrow: t("due.tomorrow"),
    "next week": t("due.nextWeek"),
    "next month": t("due.nextMonth"),
  })[word];

/** The value every issue shares, as the choice that is ticked. */
function shared(issues: IssueSummary[], of: (i: IssueSummary) => string): string[] {
  const values = new Set(issues.map(of));
  return values.size === 1 ? [...values] : [];
}

export function useChoices(pick: ListPick, issues: IssueSummary[]): Choices {
  const { directory, lookups, id: ws, slug, me } = useWorkspace();
  const navigate = useNavigate();
  const path = useRouterState({ select: (state) => state.location.pathname });
  const client = useQueryClient();
  const { change, changeEach } = useIssueChanges();
  const { send } = useWrite();
  const [first] = issues;
  const teamId = first?.team_id ?? "";
  const team = lookups.teams.get(teamId);
  const now = today();
  // Only what the choice at hand needs is asked of the server.
  const estimates = useRecords(
    "team_estimate",
    { field: "team_id", value: teamId },
    { enabled: pick === "estimate" },
  );
  const milestones = useRecords(
    "milestone",
    { field: "project_id", value: first?.project_id ?? "" },
    { enabled: pick === "milestone" && !!first?.project_id },
  );
  const reminders = useRecords(
    "reminder",
    { field: "issue_id", value: first?.id ?? "" },
    { enabled: pick === "reminder" && !!first },
  );
  const repeat = useMutation({
    ...repeatIssueMutation(),
    onSuccess: (detail) => {
      const due = detail.issue.due_on;
      toast.success(
        due != null ? t("toast.repeatsAfter", { day: formatDay(due) }) : t("toast.repeats"),
      );
    },
    onSettled: () => {
      const models = ["issue", "recurring_issue"];
      return invalidate(client, ws, staleReads(models), models);
    },
  });

  const move = useMutation({
    ...moveIssueMutation(),
    onSuccess: (moved, { path: { issue } }) => {
      const to = lookups.teams.get(moved.team_id);
      toast.success(
        t("toast.moved", {
          team: to?.name ?? t("toast.theTeam"),
          identifier: moved.identifier,
        }),
      );
      // The page of the issue moved shows it where it is now.
      const was = issues.find((i) => i.id === issue);
      if (was && decodeURIComponent(path).endsWith(`/issue/${was.identifier}`)) {
        void navigate({
          to: "/$slug/issue/$identifier",
          params: { slug, identifier: moved.identifier },
          replace: true,
        });
      }
    },
    onSettled: () => invalidate(client, ws, staleReads(MOVED), MOVED),
  });

  /** The same patch for all. */
  const all = (patch: IssuePatch) => {
    change(issues, patch);
    return issues.map((i) => patched(i, patch));
  };
  const one = (
    title: string,
    placeholder: string,
    options: Option[],
    of: (i: IssueSummary) => string,
    patch: (id: string) => IssuePatch,
  ): Choices => ({
    title,
    placeholder,
    options,
    selected: shared(issues, of),
    choose: (id) => all(patch(id)),
  });
  const orNull = (id: string) => (id === NONE ? null : id);

  switch (pick) {
    case "status":
      return one(
        t("field.status"),
        t("projects.changeStatus"),
        team ? statusOptions(team) : [],
        (i) => i.state_id,
        (state_id) => ({ state_id }),
      );
    case "priority":
      return one(
        t("field.priority"),
        t("pick.setPriority"),
        priorityOptions,
        (i) => String(i.priority),
        (id) => ({ priority: Number(id) }),
      );
    case "assignee":
      return one(
        t("issue.assignee"),
        t("pick.assignTo"),
        assigneeOptions(directory),
        (i) => i.assignee_id ?? NONE,
        (id) => ({ assignee_id: orNull(id) }),
      );
    case "delegate":
      return one(
        t("issue.delegate"),
        t("pick.delegate"),
        delegateOptions(directory),
        (i) => i.delegate_agent_id ?? NONE,
        (id) => ({ delegate_agent_id: orNull(id) }),
      );
    case "project":
      return one(
        t("projects.project"),
        t("pick.setProject"),
        projectOptions(directory),
        (i) => i.project_id ?? NONE,
        (id) => ({ project_id: orNull(id) }),
      );
    case "cycle":
      return one(
        t("issue.cycle"),
        t("pick.setCycle"),
        cycleOptions(directory, teamId),
        (i) => i.cycle_id ?? NONE,
        (id) => ({ cycle_id: orNull(id) }),
      );
    case "estimate": {
      const scale = estimates.data?.[0]?.scale ?? FIBONACCI;
      return one(
        t("issue.estimate"),
        t("pick.setEstimate"),
        [
          { id: NONE, label: t("pick.noEstimate"), icon: <Target size={14} /> },
          ...estimateChoices(scale).map((n) => ({
            id: String(n),
            label: estimateLabel(n, scale),
            icon: <Target size={14} />,
          })),
        ],
        (i) => (i.estimate == null ? NONE : String(i.estimate)),
        (id) => ({ estimate: id === NONE ? null : Number(id) }),
      );
    }
    case "due": {
      const day = (id: string, label: string) => ({
        id,
        label,
        icon: <CalendarDays size={14} />,
      });
      const set = DUE_WORDS.map((word) => {
        const found = parseDate(word, now) ?? now;
        const name = dueName(word);
        return day(String(found), `${name} · ${formatDay(found)}`);
      });
      return {
        ...one(
          t("issue.dueDate"),
          t("pick.typeDate"),
          [...set, day(NONE, t("pick.noDueDate"))],
          (i) => (i.due_on == null ? NONE : String(i.due_on)),
          (id) => ({ due_on: id === NONE ? null : Number(id) }),
        ),
        freeText: (query) => {
          const found = parseDate(query, now);
          return found === null ? null : day(String(found), formatDay(found));
        },
      };
    }
    case "labels": {
      const common = labelOptions(directory, teamId)
        .map((o) => o.id)
        .filter((id) => issues.every((i) => i.label_ids.includes(id)));
      return {
        title: t("issue.labels"),
        placeholder: t("pick.addLabels"),
        options: labelOptions(directory, teamId),
        selected: common,
        multiple: true,
        // A label all of them carry is taken off; otherwise those without it get it.
        choose: (id) => {
          const off = common.includes(id);
          const changes = issues.map((issue) => {
            const kept = issue.label_ids.filter((l) => l !== id);
            return { issue, patch: { label_ids: off ? kept : [...kept, id] } };
          });
          changeEach(changes);
          return changes.map(({ issue, patch }) => patched(issue, patch));
        },
      };
    }
    case "milestone": {
      const ordered = [...(milestones.data ?? [])].sort((a, b) =>
        a.sort_key < b.sort_key ? -1 : 1,
      );
      return {
        title: t("issue.milestone"),
        placeholder: t("issue.setMilestone"),
        options: [
          { id: NONE, label: t("issue.noMilestone"), icon: <Diamond size={14} /> },
          ...ordered.map((m) => ({ id: m.id, label: m.name, icon: <Diamond size={14} /> })),
        ],
        selected: shared(issues, (i) => i.milestone_id ?? NONE),
        choose: (id) => {
          send(
            ...issues.map((i) =>
              put("issue_milestone", { issue_id: i.id, milestone_id: orNull(id) }),
            ),
          );
          return undefined;
        },
      };
    }
    case "reminder": {
      const current = reminders.data?.[0];
      const choices = reminderChoices(Date.now());
      return {
        title: t("pick.remindMe"),
        placeholder: t("pick.remindMeHint"),
        options: [
          ...choices.map((c) => ({ id: c.label, label: c.label, icon: <Clock size={14} /> })),
          ...(current
            ? [
                {
                  id: NONE,
                  label: t("pick.removeReminder", {
                    day: formatDay(Math.floor(current.due_at / 86_400_000)),
                  }),
                  icon: <Clock size={14} />,
                },
              ]
            : []),
        ],
        selected: [],
        choose: (id) => {
          const chosen = choices.find((c) => c.label === id);
          if (chosen && first) {
            send(
              put("reminder", {
                user_id: me,
                issue_id: first.id,
                queue_id: ws,
                due_at: chosen.at,
              }),
            );
            toast.success(t("toast.reminderSet", { when: chosen.label.toLowerCase() }));
          } else if (current) send(remove("reminder", current.id));
          return undefined;
        },
      };
    }
    case "repeat":
      return {
        title: t("pick.repeat"),
        placeholder: t("pick.repeatHint"),
        options: CADENCES.map(([unit, every]) => ({
          id: `${unit}:${every}`,
          label: cadence(unit, every),
          icon: <Repeat size={14} />,
        })),
        selected: [],
        choose: (id) => {
          const [unit = 0, every = 1] = id.split(":").map(Number);
          if (first) {
            repeat.mutate({ path: { ws, issue: first.id }, body: { unit, every, today: now } });
          }
          return undefined;
        },
      };
    case "team":
      return {
        title: t("pick.moveTeam"),
        placeholder: t("pick.moveTeamHint"),
        options: directory.teams.map((other) => ({
          id: other.id,
          label: `${other.key}  ${other.name}`,
          icon: <Layers size={14} />,
        })),
        selected: teamId ? [teamId] : [],
        choose: (id) => {
          if (first && id !== first.team_id) {
            move.mutate({ path: { ws, issue: first.id }, body: { team_id: id } });
          }
          return undefined;
        },
      };
    case "relation":
      return {
        title: t("pick.addRelation"),
        placeholder: t("pick.addRelationHint"),
        options: Object.entries(RELATION_ACTIONS).map(([id, label]) => ({
          id,
          label,
          icon: <Link2 size={14} />,
        })),
        selected: [],
        choose: (id) => {
          // The menu closes first; the search for the other issue opens in its place.
          queueMicrotask(() => openPick(id as RelationPick, issues));
          return undefined;
        },
      };
  }
}
