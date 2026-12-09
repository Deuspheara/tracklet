/** Where a cycle sits in time. Days are counted since 1970-01-01; both ends belong. Pure. */
export type CycleStatus = "current" | "upcoming" | "past";

interface Span {
  starts_on: number;
  ends_on: number;
}

export function cycleStatus({ starts_on, ends_on }: Span, today: number): CycleStatus {
  if (today < starts_on) return "upcoming";
  return today <= ends_on ? "current" : "past";
}

export const endOf = (start: number, weeks: number) => start + 7 * weeks - 1;

/** The whole weeks a cycle lasts, at least one. */
export const weeksOf = ({ starts_on, ends_on }: Span) =>
  Math.max(1, Math.round((ends_on - starts_on + 1) / 7));

/** The end after an edit: it stays unless the start or the number of weeks changed. */
export const endAfterEdit = (start: number, weeks: number, was?: Span) =>
  was && start === was.starts_on && weeks === weeksOf(was) ? was.ends_on : endOf(start, weeks);

export const overlaps = (a: Span, b: Span) => a.starts_on <= b.ends_on && b.starts_on <= a.ends_on;
