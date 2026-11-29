import type { RelationKind } from "@/api/generated";

/** How a relation reads from the issue it is listed on. */
export const RELATIONS: Record<RelationKind, string> = {
  blocks: "Blocks",
  blocked_by: "Blocked by",
  related: "Related to",
  duplicate_of: "Duplicate of",
  duplicated_by: "Duplicated by",
};

/** The relations a person states; "duplicated by" is only ever read. */
export const ADDABLE: RelationKind[] = ["blocks", "blocked_by", "related", "duplicate_of"];
