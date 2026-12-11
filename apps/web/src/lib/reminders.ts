/** When "remind me" can be asked for. As the desktop offers it. */
import { t } from "@/i18n";

const HOUR_MS = 3_600_000;

const AFTER_HOURS: [label: string, hours: number][] = [
  [t("remind.hour"), 1],
  [t("due.tomorrow"), 24],
  [t("due.nextWeek"), 7 * 24],
  [t("remind.twoWeeks"), 14 * 24],
  [t("remind.month"), 30 * 24],
];

export const reminderChoices = (now: number) =>
  AFTER_HOURS.map(([label, hours]) => ({ label, at: now + hours * HOUR_MS }));
