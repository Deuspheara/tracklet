/** The activity of an issue in time order: its creation, recorded changes and comments. Pure. */
import type { Activity, DescriptionVersion, IssueComment, IssueDetail } from "@/api/generated";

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

/** What a recorded change did, after the name of who did it. */
export function describeChange({ field, from, to, actor_name }: Activity): string {
  const named: Record<string, string> = {
    state_id: "status",
    project_id: "project",
    cycle_id: "cycle",
    parent_id: "parent",
    due_date: "due date",
    delegate_agent_id: "delegate",
  };
  const what = named[field] ?? field.replaceAll("_", " ");
  const day = (value: string) =>
    field === "due_date" ? new Date(Number(value) * 86_400_000).toISOString().slice(0, 10) : value;
  // A pull request, branch or commit: `from` is what happened, `to` names it.
  if (field === "github") return gitEvent(from, to ?? "");
  if (field === "state_id") return `moved from ${from ?? "none"} to ${to ?? "none"}`;
  if (field === "assignee_id") {
    if (!to) return "removed the assignee";
    return to === actor_name ? "self-assigned the issue" : `assigned the issue to ${to}`;
  }
  if (field === "title") return `renamed the issue to “${to}”`;
  if (field === "label_ids") return to ? `set the labels to ${to}` : "removed the labels";
  if (!to) return `removed the ${what}`;
  return from ? `changed ${what} from ${day(from)} to ${day(to)}` : `set ${what} to ${day(to)}`;
}

/** What an activity entry about linked code says, as the desktop words it. */
function gitEvent(event: string | null | undefined, link: string): string {
  switch (event) {
    case "merged":
      return link.startsWith("commit ")
        ? `saw ${link} reach the default branch`
        : `saw ${link} merged`;
    case "closed":
      return `saw ${link} closed`;
    case "reopened":
      return `saw ${link} reopened`;
    case "ready":
      return `saw ${link} marked ready for review`;
    case "draft":
      return `saw ${link} turned into a draft`;
    default:
      return `linked ${link}`;
  }
}

/** What a version of the description did, after the name of who wrote it: "+12 −3" follows. */
export function describeEdit({ number, removed }: DescriptionVersion): string {
  return number === 1 && removed === 0 ? "wrote the description" : "edited the description";
}
