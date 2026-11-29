import { describe, expect, it } from "vitest";
import {
  DEFAULT_TILES,
  NEW_TILE,
  readableTiles,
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

  it("reads the desktop's form and keeps what it cannot read", () => {
    const text = '[{"kind":"number","scope":{"team":"t"},"measure":"lead_time","slice":"team"}]';
    expect(readableTiles(storedTiles(text))[0]?.tile).toEqual({
      kind: "number",
      scope: { team: "t" },
      measure: "lead_time",
      slice: "team",
      segment: null,
    });
    expect(readableTiles(stored).map((t) => t.at)).toEqual([0, 2]);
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
