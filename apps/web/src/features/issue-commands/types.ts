import type { IssueSummary, RelationKind } from "@/api/generated";

/** The relations that are made by choosing the other issue. */
export type RelationPick = Exclude<RelationKind, "duplicated_by">;
/** What is chosen by finding an issue. */
export type SearchPick = "parent" | RelationPick;
/** What is chosen from a list. */
export type ListPick =
  | "status"
  | "priority"
  | "assignee"
  | "delegate"
  | "labels"
  | "project"
  | "cycle"
  | "milestone"
  | "estimate"
  | "due"
  | "reminder"
  | "repeat"
  | "relation"
  | "team";
export type Pick = ListPick | SearchPick;

export const SEARCH_PICKS: readonly Pick[] = [
  "parent",
  "blocks",
  "blocked_by",
  "related",
  "duplicate_of",
];
export const isSearchPick = (pick: Pick): pick is SearchPick => SEARCH_PICKS.includes(pick);

/** What the keyboard and the command menu act on. */
export interface Subject {
  issues: IssueSummary[];
  /** A list or board, or the page of one issue: some keys differ. */
  place: "list" | "issue";
  /** Open a menu beside the issue itself; false when there is none for that. */
  inline?: (pick: Pick) => boolean;
  /** What the screen does its own way, such as leaving the page of a deleted issue. */
  own?: { delete?: () => void; archive?: () => void; duplicate?: () => void };
  /** Whether you follow the one issue, when the screen knows (its page); lists offer both ways. */
  following?: boolean;
}
