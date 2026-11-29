/**
 * The colour of each segment of a stacked bar, as the desktop assigns them: statuses by their
 * kind, priorities along one ramp, "nothing set" neutral, everything else in series order, and
 * what is left over as "Other". Pure.
 */
const SERIES = [
  "bg-chart-1",
  "bg-chart-2",
  "bg-chart-3",
  "bg-chart-4",
  "bg-chart-5",
  "bg-chart-6",
  "bg-chart-7",
  "bg-chart-8",
];
const RAMP = ["bg-ramp-1", "bg-ramp-2", "bg-ramp-3", "bg-ramp-4"];
const NEUTRAL = "bg-chart-neutral";
export const OTHER = "bg-chart-other";
/** Backlog is neutral; todo, in progress, done and canceled take these series. */
const OF_KIND: Record<string, number> = { "1": 2, "2": 3, "3": 6, "4": 4 };

export function segmentColors(keys: string[]): Map<string, string> {
  const colors = new Map<string, string>();
  const free = new Set(SERIES);
  const take = (preferred?: string) => {
    const color = preferred && free.has(preferred) ? preferred : [...free][0];
    if (!color) return OTHER;
    free.delete(color);
    return color;
  };
  for (const key of keys) {
    const [prefix = "", second = ""] = key.split(":");
    if (prefix === "priority") colors.set(key, RAMP[Number(second) - 1] ?? NEUTRAL);
    else if (second === "none" || (prefix === "status" && second === "0")) colors.set(key, NEUTRAL);
    else colors.set(key, take(prefix === "status" ? SERIES[OF_KIND[second] ?? -1] : undefined));
  }
  return colors;
}
