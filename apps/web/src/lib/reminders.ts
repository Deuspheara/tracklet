/** When "remind me" can be asked for. As the desktop offers it. */

const HOUR_MS = 3_600_000;

const AFTER_HOURS: [label: string, hours: number][] = [
  ["In an hour", 1],
  ["Tomorrow", 24],
  ["Next week", 7 * 24],
  ["In two weeks", 14 * 24],
  ["In a month", 30 * 24],
];

export const reminderChoices = (now: number) =>
  AFTER_HOURS.map(([label, hours]) => ({ label, at: now + hours * HOUR_MS }));
