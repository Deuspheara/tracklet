/** A team's estimate scale: which values are offered and how they read. As the desktop has it. */
import { t } from "@/i18n";

/** The stored `team_estimate.scale`; a team without one uses Fibonacci. */
export const FIBONACCI = 0;
export const LINEAR = 1;
export const TSHIRT = 2;

const SIZES = ["XS", "S", "M", "L", "XL"];

export function estimateChoices(scale: number): number[] {
  return scale === LINEAR || scale === TSHIRT ? [1, 2, 3, 4, 5] : [1, 2, 3, 5, 8, 13];
}

/** "5 points", "1 point" or "M". */
export function estimateLabel(value: number, scale: number): string {
  const size = scale === TSHIRT ? SIZES[value - 1] : undefined;
  return size ?? t("estimate.points", { count: value });
}

/** What a chip says: "5" or "M". */
export const estimateShort = (value: number, scale: number) =>
  (scale === TSHIRT ? SIZES[value - 1] : undefined) ?? String(value);
