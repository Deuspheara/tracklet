/**
 * What may be typed for a date, as the desktop's due date menu reads it: `today`, `tomorrow`,
 * weekdays (`fri`: the coming one, never today; `next fri`: that of next week), `next week`,
 * `next month`, `eom`, `in 3 days`, `+2w`, `3d`, `12 dec`, `dec 12 2027` and `2026-12-12`.
 * Days are counted since 1970-01-01. Pure.
 */
const DAY_MS = 86_400_000;
const MONTHS = [
  "january",
  "february",
  "march",
  "april",
  "may",
  "june",
  "july",
  "august",
  "september",
  "october",
  "november",
  "december",
];
const WEEKDAYS = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];

const dateOf = (day: number) => new Date(day * DAY_MS);
/** `month` is 0 to 11, and may run past either end. */
const dayOf = (year: number, month: number, date: number) => Date.UTC(year, month, date) / DAY_MS;
const monthLength = (year: number, month: number) =>
  new Date(Date.UTC(year, month + 1, 0)).getUTCDate();
/** Monday is 0. */
const weekday = (day: number) => (((day + 3) % 7) + 7) % 7;

/** A real date, or nothing: the 31st of November is not the 1st of December. */
const exact = (year: number, month: number, date: number) =>
  date >= 1 && date <= monthLength(year, month) ? dayOf(year, month, date) : null;

/** The same day of a later month, or that month's last. */
function addMonths(day: number, months: number) {
  const from = dateOf(day);
  const year = from.getUTCFullYear();
  const month = from.getUTCMonth() + months;
  return dayOf(year, month, Math.min(from.getUTCDate(), monthLength(year, month)));
}

/** At least three letters of a full name. */
function named(word: string, names: string[]) {
  if (word.length < 3) return null;
  const at = names.findIndex((name) => name.startsWith(word));
  return at < 0 ? null : at;
}

const DIGITS = /^\d+$/;

export function parseDate(input: string, today: number): number | null {
  const words = input
    .trim()
    .toLowerCase()
    .split(/[\s,]+/)
    .filter(Boolean);
  const text = words.join(" ");
  if (!text) return null;
  if (["today", "tod"].includes(text)) return today;
  if (["tomorrow", "tmr", "tom"].includes(text)) return today + 1;
  if (text === "yesterday") return today - 1;
  if (text === "next week") return today + 7;
  if (text === "next month") return addMonths(today, 1);
  if (text === "eom" || text === "end of month") {
    const at = dateOf(today);
    return dayOf(at.getUTCFullYear(), at.getUTCMonth() + 1, 0);
  }
  const offset = /^(?:in )?\+?(\d+) ?(d|days?|w|wk|weeks?|m|mo|months?)$/.exec(text);
  if (offset) {
    const [, n = "", unit = ""] = offset;
    if (unit.startsWith("d")) return today + Number(n);
    if (unit.startsWith("w")) return today + 7 * Number(n);
    return addMonths(today, Number(n));
  }
  const iso = /^(\d{4})-(\d{1,2})-(\d{1,2})$/.exec(text);
  if (iso) {
    const [, year, month, date] = iso.map(Number) as [number, number, number, number];
    return month >= 1 && month <= 12 ? exact(year, month - 1, date) : null;
  }
  const [first = "", second = "", third] = words;
  if (words.length === 1) {
    const at = named(first, WEEKDAYS);
    if (at === null) return null;
    return today + ((at - weekday(today) + 7) % 7 || 7);
  }
  if (words.length === 2 && first === "next") {
    const at = named(second, WEEKDAYS);
    if (at !== null) return today - weekday(today) + 7 + at;
  }
  if (words.length > 3) return null;
  // "12 dec" or "dec 12", either with a year.
  const [number, name] = DIGITS.test(first) ? [first, second] : [second, first];
  const month = named(name, MONTHS);
  if (!DIGITS.test(number) || month === null) return null;
  if (third !== undefined) {
    return DIGITS.test(third) ? exact(Number(third), month, Number(number)) : null;
  }
  // The coming one: this year or a later one, up to the next leap day.
  const year = dateOf(today).getUTCFullYear();
  for (let y = year; y <= year + 4; y++) {
    const day = exact(y, month, Number(number));
    if (day !== null && day >= today) return day;
  }
  return null;
}
