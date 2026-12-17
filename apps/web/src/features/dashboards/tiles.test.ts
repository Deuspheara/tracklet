import { describe, expect, it } from "vitest";
import {
  DEFAULT_TILES,
  NEW_TILE,
  placedTiles,
  replaced,
  scopeOfValue,
  scopeValue,
  storedTiles,
  swapped,
  without,
} from "./tiles";

describe("dashboard tiles", () => {
  const unknown = { kind: "heatmap", scope: "all" };
  const stored = [DEFAULT_TILES[0], unknown, DEFAULT_TILES[2]];

  it("reads the desktop's form and keeps a place for what it cannot read", () => {
    const text = '[{"kind":"number","scope":{"team":"t"},"measure":"lead_time","slice":"team"}]';
    expect(placedTiles(storedTiles(text))[0]?.tile).toEqual({
      kind: "number",
      scope: { team: "t" },
      measure: "lead_time",
      slice: "team",
      segment: null,
    });
    expect(placedTiles(stored).map((t) => t.tile?.kind ?? null)).toEqual([
      "columns",
      null,
      "columns",
    ]);
    expect(storedTiles("{")).toEqual([]);
  });

  it("edits one tile and leaves the others as stored", () => {
    expect(replaced(stored, 0, { ...NEW_TILE, slice: "cycle" })[1]).toBe(unknown);
    expect(swapped(stored, 0, 2)).toEqual([DEFAULT_TILES[2], unknown, DEFAULT_TILES[0]]);
    expect(without(stored, 0)).toEqual([unknown, DEFAULT_TILES[2]]);
  });

  it("names a scope in one value", () => {
    for (const scope of ["all", { team: "a" }, { view: "b" }] as const) {
      expect(scopeOfValue(scopeValue(scope))).toEqual(scope);
    }
    expect(scopeOfValue("nonsense")).toBe("all");
  });
});
