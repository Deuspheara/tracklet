/**
 * What a change makes of each cached query: it still stands, a few of its rows are to be read
 * again, or all of it is. Pure.
 */
import type { ChangeEvent } from "@/api/generated";
import { parseDisplay } from "@/features/issues/display/model";
import { type Filter, parseFilter } from "@/features/issues/filter/model";

/** Operation ids of the reads a screen may hold. */
export type ReadId =
  | "getDirectory"
  | "listIssues"
  | "getIssue"
  | "getInbox"
  | "getShell"
  | "listProjects"
  | "listCycles"
  | "listTriage"
  | "getArchive"
  | "getActivity"
  | "getJournal"
  | "getReview"
  | "getInsights"
  | "getProgress"
  | "listRecords";

const ISSUE_READS: ReadId[] = [
  "listIssues",
  "getIssue",
  "listProjects",
  "listCycles",
  "listTriage",
  "getArchive",
  "getActivity",
  "getJournal",
  "getReview",
  "getInsights",
  "getProgress",
  "getInbox",
];
/** What names people, teams, statuses, labels, projects or cycles. */
const NAMING_READS: ReadId[] = ["getDirectory", ...ISSUE_READS];

/**
 * Row kinds (as the server names them) and the reads that show them. A read left out here stays
 * as it is until the page is loaded again, so a new use of a kind on the server is added here.
 */
const SHOWN_BY: Record<string, ReadId[]> = {
  issue: [...ISSUE_READS, "getShell"],
  issue_activity: ["listIssues", "getIssue", "listTriage", "getInsights"],
  issue_trash: [...ISSUE_READS, "getShell"],
  issue_milestone: ["listIssues", "getIssue", "listTriage", "getInsights"],
  milestone: ["listIssues", "getInsights"],
  issue_relation: ["getIssue", "listIssues", "getInsights"],
  issue_history: ["getIssue", "getActivity", "getJournal", "getProgress"],
  comment: ["getIssue", "listIssues", "getInbox", "getActivity", "getJournal", "getInsights"],
  reaction: ["getIssue"],
  attachment: ["getIssue", "listIssues", "getInsights"],
  git_link: ["getIssue", "listIssues", "getInsights"],
  external_link: ["getIssue", "listIssues", "getInsights"],
  // The branch someone works on (TRK-208): only the issue page shows it.
  issue_workspace: ["getIssue"],
  // Where someone stands on an issue (TRK-445): only the issue page shows it.
  issue_checkpoint: ["getIssue"],
  // The description's history (TRK-209): its entries are in the issue page's feed.
  issue_description_version: ["getIssue"],
  // Whether you follow an issue (TRK-194): its page, and the lists of what you follow.
  issue_subscription: ["getIssue", "listIssues"],
  notification: ["getInbox", "getShell", "listIssues", "getInsights"],
  notification_state: ["getInbox", "getShell"],
  project: NAMING_READS,
  project_plan: ["listProjects"],
  project_team: ["listProjects", "getArchive"],
  project_update: ["listProjects"],
  workspace: [...NAMING_READS, "getShell"],
  team: [...NAMING_READS, "getShell"],
  team_profile: ["getDirectory"],
  // Looks chosen for people and projects (TRK-270): shown wherever they are named.
  user_avatar: NAMING_READS,
  project_icon: NAMING_READS,
  user: NAMING_READS,
  membership: [...NAMING_READS, "getShell"],
  workflow_state: NAMING_READS,
  label: NAMING_READS,
  cycle: NAMING_READS,
  cycle_archive: ["getDirectory", "listCycles", "getArchive"],
  cycle_note: ["listCycles"],
  document: ["getInbox"],
  team_estimate: ["getDirectory"],
  team_triage: ["listIssues", "listTriage", "getReview", "getInsights", "getShell"],
  issue_triage: ["listIssues", "getIssue", "listTriage", "getReview", "getInsights", "getShell"],
  saved_draft: ["getShell"],
  view: ["getShell"],
};

/** The reads that show any of `models`. Kinds no screen shows are ignored. */
export function staleReads(models: string[]): Set<ReadId> {
  return new Set(models.flatMap((model) => SHOWN_BY[model] ?? []));
}

/** One change, or several heard close together. */
export interface Change {
  models: string[];
  /** The rows made or changed, by kind. */
  changed: Record<string, string[]>;
  removed: Record<string, string[]>;
  /** The issues whose pages the rows show on; null when not all of them can be told. */
  issues: string[] | null;
  /** The fields written of the issues that were only changed. */
  fields: Record<string, string[]>;
  /** Kinds of which too much changed to name the rows. */
  unnamed: string[];
}

export function changeOf(event: ChangeEvent): Change {
  return {
    models: event.models,
    changed: event.changed,
    removed: event.removed,
    issues: event.issues ?? null,
    fields: event.fields ?? {},
    unnamed: event.models.filter((m) => !event.changed[m] && !event.removed[m]),
  };
}

const union = (a: string[] = [], b: string[] = []) => [...new Set([...a, ...b])];

function unionOfKinds(a: Record<string, string[]>, b: Record<string, string[]>) {
  const kinds = union(Object.keys(a), Object.keys(b));
  return Object.fromEntries(kinds.map((k) => [k, union(a[k], b[k])]));
}

/** `first` and then `next`, as one change. */
export function merge(first: Change, next: Change): Change {
  // An issue whose fields either change could not name has none to name together.
  const whole = new Set(
    [first, next].flatMap((c) => (c.changed.issue ?? []).filter((id) => !c.fields[id])),
  );
  const fields = Object.fromEntries(
    union(Object.keys(first.fields), Object.keys(next.fields))
      .filter((id) => !whole.has(id))
      .map((id) => [id, union(first.fields[id], next.fields[id])]),
  );
  return {
    models: union(first.models, next.models),
    changed: unionOfKinds(first.changed, next.changed),
    removed: unionOfKinds(first.removed, next.removed),
    issues: first.issues && next.issues ? union(first.issues, next.issues) : null,
    fields,
    unnamed: union(first.unnamed, next.unnamed),
  };
}

/** Kinds that show on the page of an issue and nowhere else it would not be named. */
const OF_AN_ISSUE = new Set([
  "issue",
  "issue_activity",
  "issue_history",
  "issue_trash",
  "issue_milestone",
  "issue_relation",
  "issue_triage",
  "comment",
  "reaction",
  "attachment",
  "git_link",
  "external_link",
  "issue_workspace",
  "issue_checkpoint",
  "issue_description_version",
  "issue_subscription",
]);
/** Kinds that change what is written in an issue, never where it stands in a list. */
const OF_WORDS = new Set([
  "issue",
  "issue_activity",
  "issue_history",
  "comment",
  "reaction",
  "attachment",
  "git_link",
  "external_link",
  "notification",
  "notification_state",
  "issue_subscription",
]);
const WORDS = new Set(["title", "description"]);

/**
 * Whether only what issues say changed: no issue came, went or moved, and none changed status,
 * assignee or any other property a list is filtered, grouped, counted or ordered by.
 */
function wordsOnly(change: Change): boolean {
  return (
    change.issues !== null &&
    change.unnamed.length === 0 &&
    !change.removed.issue &&
    change.models.every((m) => OF_WORDS.has(m)) &&
    (change.changed.issue ?? []).every((id) => change.fields[id]?.every((f) => WORDS.has(f)))
  );
}

/** What an issue must change to enter or leave a triage queue by itself. */
const QUEUE_FIELDS = ["team_id", "archived_at"];

/**
 * Whether a count or a name in the frame of the app may have changed. Of an issue's own changes
 * only its coming, going or moving can: the rest of what the frame counts has rows of its own.
 */
function movesShell(change: Change): boolean {
  return (
    staleReads(change.models.filter((m) => m !== "issue")).has("getShell") ||
    !!change.removed.issue ||
    change.unnamed.includes("issue") ||
    (change.changed.issue ?? []).some(
      (id) => change.fields[id]?.some((f) => QUEUE_FIELDS.includes(f)) ?? true,
    )
  );
}

interface ListQuery {
  q?: string | null;
  subscribed?: boolean | null;
  filter?: string | null;
  display?: string | null;
}

const fieldsOf = (filter: Filter): string[] => [
  ...filter.clauses.map((c) => c.f),
  ...filter.groups.flatMap(fieldsOf),
];

/** The fields a list's filter looks at, from the JSON the server is sent; null when unreadable. */
function filteredOn(json: string): string[] | null {
  try {
    return fieldsOf(parseFilter(JSON.parse(json)));
  } catch {
    return null;
  }
}

/** Whether new words alone can move an issue into, out of or within what `query` asks for. */
function readsWords(query: ListQuery, change: Change): boolean {
  const has = (...models: string[]) => models.some((m) => change.models.includes(m));
  // What makes someone follow an issue, or stop.
  const spoke = has("comment", "notification", "issue_subscription");
  const ordering = parseDisplay(query.display)?.ordering;
  const filtered = query.filter ? filteredOn(query.filter) : [];
  return (
    !filtered ||
    !!query.q ||
    (!!query.subscribed && spoke) ||
    // Any new word also makes its issue the last updated.
    ordering === "Updated" ||
    ordering === "Title" ||
    filtered.includes("title") ||
    (filtered.includes("subscriber") && spoke) ||
    (filtered.includes("links") && has("attachment", "git_link", "external_link"))
  );
}

/** Whether `data` holds a row, or a link to one, with an id among `ids`. */
function names(data: unknown, ids: Set<string>): boolean {
  if (Array.isArray(data)) return data.some((item) => names(item, ids));
  if (typeof data !== "object" || data === null) return false;
  return Object.entries(data).some(([key, value]) =>
    key === "id" ? ids.has(value as string) : names(value, ids),
  );
}

/** The issues of `ids` among the rows a list holds. */
function listed(data: unknown, ids: string[]): string[] {
  type Page = { items: { id: string }[] };
  const held = data as { pages?: Page[] } & Partial<Page>;
  const rows = new Set((held.pages ?? [held as Page]).flatMap((p) => p.items.map((i) => i.id)));
  return ids.filter((id) => rows.has(id));
}

export interface Held {
  id: ReadId;
  /** Of a listing of records. */
  model?: string;
  query?: ListQuery;
  data: unknown;
}

export type Plan = "keep" | "refetch" | { patch: string[] };

/** What `change` makes of one cached query. */
export function plan(held: Held, change: Change): Plan {
  const { id, data } = held;
  if (id === "listRecords") {
    return change.models.includes(held.model ?? "") ? "refetch" : "keep";
  }
  if (!staleReads(change.models).has(id)) return "keep";
  if (data === undefined) return "refetch";
  if (id === "getShell") return movesShell(change) ? "refetch" : "keep";
  const touched = new Set(change.issues ?? []);
  const only = (kinds: Set<string>) =>
    change.issues !== null && change.models.every((m) => kinds.has(m));

  // A page of an issue, and the inbox, change only with the issues they name.
  if (id === "getIssue" && only(OF_AN_ISSUE)) return names(data, touched) ? "refetch" : "keep";
  if (id === "getInbox" && only(OF_AN_ISSUE)) return names(data, touched) ? "refetch" : "keep";

  if (!wordsOnly(change)) return "refetch";
  switch (id) {
    // Counts and courses: no word moves them.
    case "listProjects":
    case "listCycles":
    case "getProgress":
      return "keep";
    case "getArchive":
    case "listTriage":
      return names(data, touched) ? "refetch" : "keep";
    case "getInsights":
      return readsWords(held.query ?? {}, change) ? "refetch" : "keep";
    case "listIssues": {
      if (readsWords(held.query ?? {}, change)) return "refetch";
      const rows = listed(data, [...touched]);
      return rows.length ? { patch: rows } : "keep";
    }
    default:
      return "refetch";
  }
}
