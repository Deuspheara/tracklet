/**
 * The dates a repeating issue falls on, as the server counts them (`model/src/recurrence.rs`).
 * Days are counted since 1970-01-01. Pure.
 */
import { t } from "@/i18n";

export const UNITS = ["day", "week", "month", "year"] as const;
const DAY_MS = 86_400_000;
/** Years 0 to 9999, as the server counts a series: a stored date outside is read as its end. */
const FIRST_DAY = -719_528;
const LAST_DAY = 2_932_896;
const within = (day: number, first: number) => Math.min(LAST_DAY, Math.max(first, day));
const EVERY = {
  day: "every.day",
  week: "every.week",
  month: "every.month",
  year: "every.year",
} as const;

/** "Every week", "Every 3 months". */
export function cadence(unit: number, every: number): string {
  return t(EVERY[UNITS[unit] ?? "year"], { count: every });
}

/** The day `months` after `day`, on the same day of the month or its last one. */
function addMonths(day: number, months: number): number {
  const from = new Date(day * DAY_MS);
  const year = from.getUTCFullYear();
  const month = from.getUTCMonth() + months;
  const length = new Date(Date.UTC(year, month + 1, 0)).getUTCDate();
  return Date.UTC(year, month, Math.min(from.getUTCDate(), length)) / DAY_MS;
}

/** The first day after `after` of a series starting at `anchor`, counted from the anchor. */
export function nextOccurrence(anchor: number, unit: number, every: number, after: number) {
  const step = Math.min(365, Math.max(1, every));
  anchor = within(anchor, FIRST_DAY);
  after = within(after, FIRST_DAY - 1);
  if (after < anchor) return anchor;
  if (unit < 2) {
    const days = unit === 0 ? step : step * 7;
    return anchor + (Math.floor((after - anchor) / days) + 1) * days;
  }
  const months = unit === 2 ? step : step * 12;
  let n = Math.max(0, Math.floor((after - anchor) / (31 * months)));
  while (addMonths(anchor, n * months) <= after) n++;
  return addMonths(anchor, n * months);
}
