/** The issues waiting to be accepted into a team. */

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate } from "@tanstack/react-router";
import { Check, Clock, Copy, X } from "lucide-react";
import { useRef, useState } from "react";
import { errorMessage } from "@/api/errors";
import type { Line, TriageDecision, Waiting } from "@/api/generated";
import { listTriageOptions, triageIssueMutation } from "@/api/generated/@tanstack/react-query.gen";
import { Avatar } from "@/components/tracklet/avatar";
import { EmptyState } from "@/components/tracklet/empty-state";
import { IconButton } from "@/components/tracklet/icon-button";
import { PriorityIcon } from "@/components/tracklet/priority-icon";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { shortcut } from "@/features/commands/keymap";
import { useScreenCommands } from "@/features/commands/store";
import { useIssueSubject } from "@/features/issue-commands/subject";
import { useUpdateIssue } from "@/features/issues/mutations";
import { IssueSearchDialog } from "@/features/issues/pickers/issue-search";
import { PriorityPicker } from "@/features/issues/pickers/property-pickers";
import { type Selection, stretch, toggle } from "@/features/issues/selection";
import { useListKeys } from "@/features/issues/use-list-keys";
import { PeekPanel } from "@/features/peek/peek-panel";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";
import { invalidate } from "@/features/workspace/live";
import { userName } from "@/features/workspace/lookups";
import { t } from "@/i18n";
import { ago, formatDate } from "@/lib/dates";
import { PRIORITIES } from "@/lib/priority";
import { TriageDialog } from "./triage-dialog";

const SNOOZES: [string, number][] = [
  [t("triage.days", { count: 1 }), 1],
  [t("triage.weeks", { count: 1 }), 7],
  [t("triage.weeks", { count: 2 }), 14],
  [t("triage.months", { count: 1 }), 30],
];

type Verdict = "accept" | "decline" | "duplicate";
type Asking = { about: Waiting[]; verdict: Verdict };

export function TriagePage({ teamKey }: { teamKey: string }) {
  const { lookups } = useWorkspace();
  const team = lookups.teamsByKey.get(teamKey.toUpperCase());
  if (!team) {
    return (
      <>
        <PageHeader crumbs={[teamKey]} />
        <EmptyState title={t("team.notFound")} />
      </>
    );
  }
  return <Queue key={team.id} teamId={team.id} name={team.name} />;
}

function Queue({ teamId, name }: { teamId: string; name: string }) {
  const { id: ws, slug } = useWorkspace();
  const navigate = useNavigate();
  const client = useQueryClient();
  const [snoozed, setSnoozed] = useState(false);
  const [asking, setAsking] = useState<Asking | null>(null);
  const [original, setOriginal] = useState<string | null>(null);
  const query = useQuery(listTriageOptions({ path: { ws, team: teamId }, query: { snoozed } }));
  const decide = useMutation({
    ...triageIssueMutation(),
    onSettled: () =>
      invalidate(client, ws, new Set(["listTriage", "listIssues", "getIssue", "getShell"])),
  });
  const send = (issue: string, body: TriageDecision) =>
    decide.mutate({ path: { ws, issue }, body });

  const confirm = (comment: Line[]) => {
    if (!asking) return;
    const { about, verdict } = asking;
    for (const { issue } of about) {
      send(
        issue.id,
        verdict === "duplicate"
          ? { action: verdict, original: original ?? "", comment }
          : { action: verdict, comment },
      );
    }
    setSelected(new Set());
  };
  const picked = useRef(false);
  const close = () => {
    picked.current = false;
    setAsking(null);
    setOriginal(null);
  };
  const waiting = query.data?.waiting ?? [];
  const [cursor, setCursor] = useState<string | null>(null);
  const [selected, setSelected] = useState<Selection>(new Set());
  const [snoozing, setSnoozing] = useState<string | null>(null);
  const [peeking, setPeeking] = useState(false);
  const current = waiting.find((w) => w.issue.id === cursor);
  const ticked = waiting.filter((w) => selected.has(w.issue.id));
  /** What a key decides on: the ticked issues, else the one under the cursor. */
  const targets = ticked.length ? ticked : current ? [current] : [];
  const ask = (verdict: Verdict, about = targets) => {
    // Only one issue at a time is somebody's duplicate.
    if (about.length === 0 || (verdict === "duplicate" && about.length > 1)) return;
    setAsking({ about, verdict });
  };
  useIssueSubject({ issues: targets.map((w) => w.issue), place: "list" });
  const step = (by: 1 | -1) => {
    const at = waiting.findIndex((w) => w.issue.id === cursor);
    const next = at < 0 ? 0 : Math.min(waiting.length - 1, Math.max(0, at + by));
    return waiting[next]?.issue.id ?? null;
  };
  useListKeys({
    move: (by) => setCursor(step(by)),
    open: () => {
      if (!current) return;
      const { identifier } = current.issue;
      void navigate({ to: "/$slug/issue/$identifier", params: { slug, identifier } });
    },
    peek: () => setPeeking((open) => !open && cursor !== null),
    select: () => cursor && setSelected(toggle(selected, cursor)),
    extend: (by) => {
      const next = step(by);
      if (!cursor || !next || next === cursor) return;
      setSelected(stretch(selected, cursor, next));
      setCursor(next);
    },
    all: () => setSelected(new Set(waiting.map((w) => w.issue.id))),
    clear: () => (peeking ? setPeeking(false) : setSelected(new Set())),
  });
  const decision = (
    verdict: Verdict,
    label: string,
    icon: typeof Check,
    action: `tracklet::Triage${Capitalize<Verdict>}`,
  ) => ({
    id: `triage-${verdict}`,
    label,
    icon,
    ...shortcut("triage", action),
    run: () => ask(verdict),
  });
  useScreenCommands(
    targets.length
      ? [
          decision("accept", t("triage.acceptCommand"), Check, "tracklet::TriageAccept"),
          decision("decline", t("triage.decline"), X, "tracklet::TriageDecline"),
          decision("duplicate", t("triage.duplicateCommand"), Copy, "tracklet::TriageDuplicate"),
          {
            id: "triage-snooze",
            label: t("triage.snoozeCommand"),
            icon: Clock,
            ...shortcut("triage", "tracklet::TriageSnooze"),
            run: () => setSnoozing(cursor ?? targets[0]?.issue.id ?? null),
          },
        ]
      : [],
  );

  return (
    <>
      <PageHeader
        title={t("triage.title", { team: name })}
        crumbs={[name, t("nav.triage")]}
        actions={
          (snoozed || !!query.data?.snoozed) && (
            <button
              type="button"
              aria-pressed={snoozed}
              onClick={() => setSnoozed(!snoozed)}
              className="flex h-7 items-center rounded-md border border-strong px-2.5 font-medium text-fg-tertiary aria-pressed:bg-control-active aria-pressed:text-fg"
            >
              {snoozed
                ? t("triage.hideSnoozed")
                : t("triage.showSnoozed", { count: query.data?.snoozed ?? 0 })}
            </button>
          )
        }
      />
      <div className="min-h-0 flex-1 overflow-y-auto">
        {query.error && (
          <EmptyState title={t("triage.loadFailed")}>{errorMessage(query.error)}</EmptyState>
        )}
        {query.data && !query.data.enabled && (
          <EmptyState title={t("triage.off")}>{t("triage.offHint")}</EmptyState>
        )}
        {query.data?.enabled && waiting.length === 0 && (
          <EmptyState title={t("triage.empty")}>{t("triage.emptyHint")}</EmptyState>
        )}
        <ul aria-label={t("triage.waiting")}>
          {waiting.map((w) => (
            <Row
              key={w.issue.id}
              waiting={w}
              active={w.issue.id === cursor}
              checked={selected.has(w.issue.id)}
              onHover={() => setCursor(w.issue.id)}
              onAsk={(verdict) => ask(verdict, [w])}
              snoozing={snoozing === w.issue.id}
              onSnoozing={(open) => setSnoozing(open ? w.issue.id : null)}
              onSnooze={(days) => {
                // Opened by the key, it puts off everything the key decides on.
                const about = ticked.some((t) => t.issue.id === w.issue.id) ? ticked : [w];
                for (const t of about) send(t.issue.id, { action: "snooze", days });
                setSelected(new Set());
              }}
            />
          ))}
        </ul>
      </div>
      {peeking && current && (
        <PeekPanel identifier={current.issue.identifier} onClose={() => setPeeking(false)} />
      )}
      {asking?.verdict === "duplicate" && !original && (
        <IssueSearchDialog
          title={t("relation.duplicateOf")}
          exclude={asking.about.map((w) => w.issue.id)}
          onPick={(issue) => {
            picked.current = true;
            setOriginal(issue.id);
          }}
          // Picking closes the search too; only giving up ends the question.
          onClose={() => !picked.current && close()}
        />
      )}
      {asking && (asking.verdict !== "duplicate" || original) && (
        <TriageDialog
          title={t(TITLES[asking.verdict], {
            what:
              asking.about.length === 1
                ? (asking.about[0]?.issue.identifier ?? "")
                : t("cmd.issueCount", { count: asking.about.length }),
          })}
          confirm={LABELS[asking.verdict]}
          onConfirm={confirm}
          onClose={close}
        />
      )}
    </>
  );
}

const LABELS = {
  accept: t("triage.accept"),
  decline: t("triage.decline"),
  duplicate: t("triage.markDuplicate"),
} as const;
const TITLES = {
  accept: "triage.acceptTitle",
  decline: "triage.declineTitle",
  duplicate: "triage.duplicateTitle",
} as const;

function Row({
  waiting: { issue, snoozed_until },
  active,
  checked,
  onHover,
  onAsk,
  snoozing,
  onSnoozing,
  onSnooze,
}: {
  waiting: Waiting;
  /** The row the keyboard is on. */
  active: boolean;
  checked: boolean;
  onHover: () => void;
  onAsk: (verdict: Verdict) => void;
  /** Whether the row's list of snoozes is open. */
  snoozing: boolean;
  onSnoozing: (open: boolean) => void;
  onSnooze: (days: number) => void;
}) {
  const { slug, lookups } = useWorkspace();
  const update = useUpdateIssue();
  const creator = userName(lookups, issue.creator_id);
  return (
    <li
      aria-label={`${issue.identifier} ${issue.title}`}
      data-active={active || undefined}
      onMouseMove={onHover}
      className={`flex h-12 items-center gap-2.5 border-b border-subtle px-5 data-active:bg-row-hover ${checked ? "bg-row-selected" : ""}`}
    >
      <PriorityPicker
        value={issue.priority}
        onChange={(priority) => update(issue.id, { priority })}
        trigger={
          <button
            type="button"
            aria-label={t("field.priorityValue", { value: PRIORITIES[issue.priority] ?? "" })}
            className="flex size-6 items-center justify-center rounded-sm hover:bg-popover-hover"
          >
            <PriorityIcon priority={issue.priority} />
          </button>
        }
      />
      <span className="w-16 shrink-0 font-mono text-xs text-fg-meta">{issue.identifier}</span>
      <Link
        to="/$slug/issue/$identifier"
        params={{ slug, identifier: issue.identifier }}
        className="min-w-0 flex-1 truncate font-medium text-fg"
      >
        {issue.title}
      </Link>
      {snoozed_until != null && (
        <span className="shrink-0 text-xs text-fg-tertiary">
          {t("triage.snoozedUntil", { date: formatDate(snoozed_until) })}
        </span>
      )}
      <Avatar name={creator} />
      <span className="w-16 shrink-0 text-right text-xs text-fg-tertiary">
        {ago(issue.created_at)}
      </span>
      <IconButton label={t("triage.accept")} onClick={() => onAsk("accept")}>
        <Check size={15} className="text-ok" />
      </IconButton>
      <IconButton label={t("triage.decline")} onClick={() => onAsk("decline")}>
        <X size={15} className="text-danger" />
      </IconButton>
      <IconButton label={t("triage.markDuplicate")} onClick={() => onAsk("duplicate")}>
        <Copy size={14} />
      </IconButton>
      <DropdownMenu open={snoozing} onOpenChange={onSnoozing}>
        <DropdownMenuTrigger
          aria-label={t("triage.snooze")}
          className="ui-button flex size-7 items-center justify-center rounded-full text-fg-tertiary hover:bg-popover-hover hover:text-fg"
        >
          <Clock size={14} />
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="w-32">
          {SNOOZES.map(([label, days]) => (
            <DropdownMenuItem key={days} onClick={() => onSnooze(days)}>
              {label}
            </DropdownMenuItem>
          ))}
        </DropdownMenuContent>
      </DropdownMenu>
    </li>
  );
}
