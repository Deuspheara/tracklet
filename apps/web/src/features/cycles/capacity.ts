/** What the last cycles say fits in one, worded as the desktop words it. Pure. */

import type { Cycle } from "@/api/generated";
import { t } from "@/i18n";
import { cycleStatus } from "./dates";

/** Cycles the capacity is averaged over. */
const LOOK_BACK = 3;

/** For a cycle still ahead or running, when at least one has ended. */
export function capacityText(cycles: Cycle[], cycle: Cycle, today: number): string | null {
  if (cycleStatus(cycle, today) === "past") return null;
  const past = cycles
    .filter((c) => c.ends_on < today)
    .sort((a, b) => b.ends_on - a.ends_on)
    .slice(0, LOOK_BACK);
  if (past.length === 0) return null;
  // Estimate points when issues carry them, else a number of issues.
  const points = past.some((c) => c.points.done > 0);
  const done = past.reduce((sum, c) => sum + (points ? c.points : c.progress).done, 0);
  const amount = done / past.length;
  const planned = (points ? cycle.points : cycle.progress).total;
  if (amount <= 0) return t("cycles.capacityNone", { planned });
  const about = Math.round(amount * 10) / 10;
  const share = Math.round((planned / amount) * 100);
  return t(points ? "cycles.capacityPoints" : "cycles.capacityIssues", {
    count: about,
    planned,
    share,
  });
}
