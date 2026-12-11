/** What can be measured and how the bars can be split. */

import type { GetInsightsData } from "@/api/generated";
import type { Grouping } from "@/features/issues/display/model";
import { t } from "@/i18n";

export type Measure = NonNullable<GetInsightsData["query"]>["measure"] & string;

export const MEASURES: [Measure, string][] = [
  ["count", t("insights.measure.count")],
  ["estimate", t("insights.measure.estimate")],
  ["lead_time", t("insights.measure.leadTime")],
  ["cycle_time", t("insights.measure.cycleTime")],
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
