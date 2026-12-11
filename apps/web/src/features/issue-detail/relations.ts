import type { RelationKind } from "@/api/generated";
import { t } from "@/i18n";

/** How a relation reads from the issue it is listed on. */
export const RELATIONS: Record<RelationKind, string> = {
  blocks: t("projects.blocks"),
  blocked_by: t("projects.blockedBy"),
  related: t("relation.related"),
  duplicate_of: t("relation.duplicateOf"),
  duplicated_by: t("relation.duplicatedBy"),
};

/** The relations a person states; "duplicated by" is only ever read. */
export const ADDABLE: RelationKind[] = ["blocks", "blocked_by", "related", "duplicate_of"];
