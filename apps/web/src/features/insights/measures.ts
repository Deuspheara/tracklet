/** What can be measured and how the bars can be split. */
import type { GetInsightsData } from "@/api/generated";
import type { Grouping } from "@/features/issues/display/model";

export type Measure = NonNullable<GetInsightsData["query"]>["measure"] & string;

export const MEASURES: [Measure, string][] = [
  ["count", "Issue count"],
  ["estimate", "Estimate points"],
  ["lead_time", "Lead time"],
  ["cycle_time", "Cycle time"],
];

export const SPLITS: Grouping[] = [
  "Status",
  "Assignee",
  "Priority",
  "Label",
  "Project",
  "Cycle",
  "Team",
];

export const measureName = (measure: Measure) => MEASURES.find(([m]) => m === measure)?.[1] ?? "";

/** A median of days: it does not add up, so its bars are not cut into parts. */
export const isDuration = (measure: Measure) => measure === "lead_time" || measure === "cycle_time";
