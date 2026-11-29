/** Each assignee's part of a cycle, the busiest first, canceled work aside. Pure. */
import type { Bar } from "@/api/generated";

/** The status kind a segment's key names: `status:3:Done`. */
const kindOf = (key: string) => key.split(":")[1];

export function shares(bars: Bar[]) {
  return bars
    .map(({ key, name, parts }) => {
      const count = (wanted: (kind?: string) => boolean) =>
        parts.reduce((n, p) => n + (wanted(kindOf(p.key)) ? p.issues : 0), 0);
      return {
        key,
        name,
        done: count((kind) => kind === "3"),
        total: count((kind) => kind !== "4"),
      };
    })
    .filter((share) => share.total > 0)
    .sort((a, b) => b.total - a.total || a.name.localeCompare(b.name));
}
