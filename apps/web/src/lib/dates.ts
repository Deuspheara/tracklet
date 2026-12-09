/** Dates as the desktop shows them. The API sends whole days (since 1970) and milliseconds. */

const DAY_MS = 86_400_000;

const thisYear = new Intl.DateTimeFormat("en-US", {
  month: "short",
  day: "numeric",
  timeZone: "UTC",
});
const otherYear = new Intl.DateTimeFormat("en-US", {
  month: "short",
  day: "numeric",
  year: "numeric",
  timeZone: "UTC",
});

/** "May 14", with the year when it is not the current one. */
export function formatDay(day: number, now = Date.now()): string {
  const date = new Date(day * DAY_MS);
  const same = date.getUTCFullYear() === new Date(now).getUTCFullYear();
  return (same ? thisYear : otherYear).format(date);
}

/** The day of a moment, as the reader's calendar has it. */
export const formatDate = (ms: number, now = Date.now()) => formatDay(today(new Date(ms)), now);

/** Today in the reader's time zone, as a day number. */
export function today(now = new Date()): number {
  return Math.floor(Date.UTC(now.getFullYear(), now.getMonth(), now.getDate()) / DAY_MS);
}

/** `2026-05-14` for a day number, and back, for date inputs. */
export const dayToInput = (day: number) => new Date(day * DAY_MS).toISOString().slice(0, 10);
export function inputToDay(value: string): number | null {
  const ms = Date.parse(`${value}T00:00:00Z`);
  return Number.isNaN(ms) ? null : Math.floor(ms / DAY_MS);
}

/** "just now", "5min ago", "3h ago", "2d ago". */
export function ago(ms: number, now = Date.now()): string {
  const seconds = Math.max(0, now - ms) / 1000;
  if (seconds < 60) return "just now";
  if (seconds < 3600) return `${Math.round(seconds / 60)}min ago`;
  if (seconds < 86_400) return `${Math.floor(seconds / 3600)}h ago`;
  return `${Math.floor(seconds / 86_400)}d ago`;
}

/** How soon something comes, shortly: "in 5h". Past or imminent: "soon". */
export function until(ms: number, now = Date.now()): string {
  const seconds = (ms - now) / 1000;
  if (seconds < 60) return "soon";
  if (seconds < 3600) return `in ${Math.round(seconds / 60)}min`;
  if (seconds < 86_400) return `in ${Math.round(seconds / 3600)}h`;
  return `in ${Math.round(seconds / 86_400)}d`;
}

/** How long something has lasted, shortly: "5h", "3d". */
export function age(since: number, now = Date.now()): string {
  const hours = Math.max(0, now - since) / 3_600_000;
  return hours < 24 ? `${Math.floor(hours)}h` : `${Math.floor(hours / 24)}d`;
}
