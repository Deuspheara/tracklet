import { locale } from "@/i18n";
/** Days as places along the timeline, and what dragging a bar does to them. Pure. */

export const ZOOMS = { week: 14, month: 5, quarter: 2 } as const;
export type Zoom = keyof typeof ZOOMS;

export interface Dates {
  start: number;
  /** Never before `start`. */
  end: number;
}

/** A project with only one date is a mark on that day. */
export function datesOf(start?: number | null, target?: number | null): Dates | null {
  const first = start ?? target;
  const last = target ?? start;
  return first == null || last == null
    ? null
    : { start: Math.min(first, last), end: Math.max(first, last) };
}

/** The days shown: every bar and today, with room around them. */
export function span(bars: Dates[], today: number) {
  const from = Math.min(today, ...bars.map((b) => b.start)) - 21;
  const to = Math.max(today, ...bars.map((b) => b.end)) + 60;
  return { from, days: to - from + 1 };
}

const DAY_MS = 86_400_000;
const MONTH = new Intl.DateTimeFormat(locale(), { month: "short", timeZone: "UTC" });

/** The first day of each month in the range, with its name; January carries the year. */
export function months(from: number, days: number) {
  const out: { day: number; label: string }[] = [];
  const first = new Date(from * DAY_MS);
  let year = first.getUTCFullYear();
  let month = first.getUTCMonth() + (first.getUTCDate() === 1 ? 0 : 1);
  for (;;) {
    const day = Date.UTC(year, month, 1) / DAY_MS;
    if (day >= from + days) return out;
    const date = new Date(day * DAY_MS);
    const label = MONTH.format(date);
    out.push({
      day,
      label: date.getUTCMonth() === 0 ? `${label} ${date.getUTCFullYear()}` : label,
    });
    year = date.getUTCFullYear();
    month = date.getUTCMonth() + 1;
  }
}

export type Drag = "move" | "start" | "end";

/** The dates a bar has after being dragged `by` days by its middle or one of its ends. */
export function dragged({ start, end }: Dates, how: Drag, by: number): Dates {
  if (how === "move") return { start: start + by, end: end + by };
  if (how === "start") return { start: Math.min(start + by, end), end };
  return { start, end: Math.max(end + by, start) };
}
