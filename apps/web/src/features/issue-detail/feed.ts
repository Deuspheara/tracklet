/** The activity of an issue in time order: its creation, recorded changes and comments. Pure. */

import type { Activity, DescriptionVersion, IssueComment, IssueDetail } from "@/api/generated";
import { signatureWords } from "@/features/agent/signed";
import { t } from "@/i18n";
import { PRIORITIES } from "@/lib/priority";

export type FeedItem =
  | { kind: "created"; at: number; by: string }
  | { kind: "event"; at: number; event: Activity }
  /** A stretch of edits to the description (TRK-209), placed at its last edit. */
  | { kind: "description"; at: number; version: DescriptionVersion }
  /** A thread: a comment and its replies. */
  | { kind: "thread"; at: number; comment: IssueComment; replies: IssueComment[] };

export function buildFeed(detail: IssueDetail): FeedItem[] {
  const ids = new Set(detail.comments.map((c) => c.id));
  const isReply = (c: IssueComment) => !!c.parent_id && ids.has(c.parent_id);
  const threads: FeedItem[] = detail.comments
    .filter((c) => !isReply(c))
    .map((comment) => ({
      kind: "thread",
      at: comment.created_at,
      comment,
      replies: detail.comments.filter((r) => r.parent_id === comment.id),
    }));
  const events: FeedItem[] = detail.activity.map((event) => ({
    kind: "event",
    at: event.created_at,
    event,
  }));
  const edits: FeedItem[] = detail.description_versions.map((version) => ({
    kind: "description",
    at: version.updated_at,
    version,
  }));
  return [
    { kind: "created", at: detail.issue.created_at, by: detail.issue.creator_id },
    ...[...events, ...edits, ...threads].sort((a, b) => a.at - b.at),
  ];
}

/** A line of the feed: recorded changes made together read as one. */
export type FeedLine =
  | Exclude<FeedItem, { kind: "event" }>
  | { kind: "events"; at: number; events: Activity[] };

const TOGETHER_MS = 5000;

/** What a forge did is told in long lines, each of which keeps its own. */
const fromForge = ({ field }: Activity) => field === "github" || field === "external";

/** Joins the changes one person made within five seconds, as the desktop does, when they are
 * signed alike: one line says one signature. */
export function mergeEvents(feed: FeedItem[]): FeedLine[] {
  const lines: FeedLine[] = [];
  for (const item of feed) {
    if (item.kind !== "event") {
      lines.push(item);
      continue;
    }
    const last = lines.at(-1);
    const before = last?.kind === "events" ? last.events.at(-1) : undefined;
    if (
      last?.kind === "events" &&
      before &&
      before.actor_id === item.event.actor_id &&
      !fromForge(before) &&
      !fromForge(item.event) &&
      signatureWords(before.signature) === signatureWords(item.event.signature) &&
      item.at - last.at <= TOGETHER_MS
    ) {
      last.events.push(item.event);
      last.at = item.at;
    } else lines.push({ kind: "events", at: item.at, events: [item.event] });
  }
  return lines;
}

/** The labels a change put on and took off; both sides are lists of names. */
export function labelChanges({ from, to }: Activity): { added: boolean; name: string }[] {
  const was = from ? from.split(", ") : [];
  const now = to ? to.split(", ") : [];
  return [
    ...now.filter((n) => !was.includes(n)).map((name) => ({ added: true, name })),
    ...was.filter((n) => !now.includes(n)).map((name) => ({ added: false, name })),
  ];
}

/** The server names a recorded priority in English. */
const SENT_PRIORITIES = ["No priority", "Urgent", "High", "Medium", "Low"];

/** What a recorded change did, after the name of who did it. */
export function describeChange(event: Activity): string {
  const { field, from, to, actor_name } = event;
  const named: Record<string, string> = {
    state_id: t("feed.what.status"),
    project_id: t("feed.what.project"),
    cycle_id: t("feed.what.cycle"),
    parent_id: t("feed.what.parent"),
    due_date: t("feed.what.dueDate"),
    delegate_agent_id: t("feed.what.delegate"),
    priority: t("feed.what.priority"),
    estimate: t("feed.what.estimate"),
    milestone: t("feed.what.milestone"),
  };
  const what = named[field] ?? field.replaceAll("_", " ");
  const said = (value: string) => {
    if (field === "priority") return PRIORITIES[SENT_PRIORITIES.indexOf(value)] ?? value;
    if (field !== "due_date") return value;
    return new Date(Number(value) * 86_400_000).toISOString().slice(0, 10);
  };
  // A pull or merge request, branch or commit: `from` is what happened, `to` names it. The server
  // writes `github` for GitHub and `external` for every other forge.
  if (field === "github" || field === "external") return gitEvent(from, to ?? "");
  if (field === "state_id")
    return t("feed.moved", { from: from ?? t("common.none"), to: to ?? t("common.none") });
  if (field === "assignee_id") {
    if (!to) return t("feed.unassigned");
    return to === actor_name ? t("feed.selfAssigned") : t("feed.assigned", { to });
  }
  if (field === "title") return t("feed.renamed", { to: to ?? "" });
  if (field === "label_ids") {
    const said = labelChanges(event).map(
      ({ added, name }) => `${t(added ? "feed.addedLabel" : "feed.removedLabel")} ${name}`,
    );
    if (said.length) return said.join(` ${t("feed.and")} `);
    return to ? t("feed.labels", { to }) : t("feed.noLabels");
  }
  if (field === "project_id")
    return to ? t("feed.addedToProject", { name: to }) : t("feed.removedFromProject");
  if (!to) return t("feed.removed", { what });
  return from
    ? t("feed.changed", { what, from: said(from), to: said(to) })
    : t("feed.set", { what, to: said(to) });
}

/** What an activity entry about linked code says, as the desktop words it. */
function gitEvent(event: string | null | undefined, link: string): string {
  switch (event) {
    case "merged":
      return link.startsWith("commit ")
        ? t("feed.reachedDefault", { link })
        : t("feed.merged", { link });
    case "closed":
      return t("feed.closed", { link });
    case "reopened":
      return t("feed.reopened", { link });
    case "ready":
      return t("feed.ready", { link });
    case "draft":
      return t("feed.draft", { link });
    default:
      return t("feed.linked", { link });
  }
}

/** What a version of the description did, after the name of who wrote it: "+12 −3" follows. */
export function describeEdit({ number, removed }: DescriptionVersion): string {
  return number === 1 && removed === 0 ? t("feed.wrote") : t("feed.edited");
}
