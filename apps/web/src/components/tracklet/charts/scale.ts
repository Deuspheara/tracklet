/** Numbers as places on a chart's axis. Pure. */
import { locale } from "@/i18n";

/** A round top for an axis reaching `most`, and the ticks up to it. */
export function ticks(most: number, count = 4): number[] {
  if (most <= 0) return [0, 1];
  const rough = most / count;
  const power = 10 ** Math.floor(Math.log10(rough));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * power).find((s) => s >= rough) ?? 10 * power;
  // Counts are whole.
  const whole = Math.max(1, Math.ceil(step));
  const top = Math.ceil(most / whole) * whole;
  return Array.from({ length: top / whole + 1 }, (_, i) => i * whole);
}

const tenths = new Intl.NumberFormat(locale(), {
  minimumFractionDigits: 1,
  maximumFractionDigits: 1,
  useGrouping: false,
});

/** "4", "4.5" — never a long tail of digits. */
export const short = (value: number) =>
  Number.isInteger(value) ? String(value) : tenths.format(value);
