/**
 * The charts of a dashboard, in the JSON the desktop stores. A tile this build cannot read
 * (written by a newer one) is not drawn, and editing the others keeps it. Pure.
 */

import { z } from "zod";
import type { Grouping } from "@/features/issues/display/model";
import { t } from "@/i18n";

export const DIMENSIONS = [
  "status",
  "assignee",
  "priority",
  "label",
  "project",
  "cycle",
  "team",
] as const;
export type Dimension = (typeof DIMENSIONS)[number];

export const GROUPING_OF: Record<Dimension, Grouping> = {
  status: "Status",
  assignee: "Assignee",
  priority: "Priority",
  label: "Label",
  project: "Project",
  cycle: "Cycle",
  team: "Team",
};

export const KINDS = [
  ["columns", t("dashboards.kind.columns")],
  ["trend", t("dashboards.kind.trend")],
  ["number", t("dashboards.kind.number")],
] as const;

const scope = z.union([
  z.literal("all"),
  z.strictObject({ team: z.string() }),
  z.strictObject({ project: z.string() }),
  z.strictObject({ view: z.string() }),
]);
export type Scope = z.infer<typeof scope>;

const tile = z.object({
  kind: z.enum(["columns", "trend", "number"]),
  scope,
  measure: z.enum(["count", "estimate", "lead_time", "cycle_time"]),
  slice: z.enum(DIMENSIONS),
  segment: z.enum(DIMENSIONS).nullish().default(null),
});
export type Tile = z.infer<typeof tile>;

export const NEW_TILE: Tile = {
  kind: "columns",
  scope: "all",
  measure: "count",
  slice: "status",
  segment: null,
};

/** The charts a new dashboard starts with. */
export const DEFAULT_TILES: Tile[] = [
  NEW_TILE,
  { ...NEW_TILE, kind: "trend" },
  { ...NEW_TILE, slice: "assignee", segment: "status" },
  { ...NEW_TILE, slice: "priority" },
];

/** The server's limit on the stored text. */
export const MAX_BYTES = 20_000;

export function storedTiles(json: string): unknown[] {
  try {
    const raw: unknown = JSON.parse(json);
    return Array.isArray(raw) ? raw : [];
  } catch {
    return [];
  }
}

/** The tiles that can be drawn, each with its place among the stored ones. */
export const readableTiles = (stored: unknown[]) =>
  stored.flatMap((value, at) => {
    const read = tile.safeParse(value);
    return read.success ? [{ at, tile: read.data }] : [];
  });

/** `stored` with the tiles at two places exchanged. */
export function swapped(stored: unknown[], a: number, b: number): unknown[] {
  const next = [...stored];
  [next[a], next[b]] = [next[b], next[a]];
  return next;
}

export const replaced = (stored: unknown[], at: number, next: Tile) =>
  stored.map((value, i) => (i === at ? next : value));

export const without = (stored: unknown[], at: number) => stored.filter((_, i) => i !== at);

/** A scope as one value of a select, and back. */
export const scopeValue = (s: Scope) =>
  s === "all" ? "all" : (Object.entries(s)[0]?.join(":") ?? "all");

export function scopeOfValue(value: string): Scope {
  const [of, id] = value.split(":");
  if (id && (of === "team" || of === "project" || of === "view")) {
    return { [of]: id } as Scope;
  }
  return "all";
}
