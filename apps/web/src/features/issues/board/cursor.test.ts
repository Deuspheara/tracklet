import { describe, expect, it } from "vitest";
import { dropIndex, stepCursor } from "./cursor";

describe("the board's cursor", () => {
  const lengths = [2, 0, 3];
  it("starts on the first card", () => {
    expect(stepCursor([0, 1], null, 1, 0)).toEqual({ column: 1, row: 0 });
    expect(stepCursor([0], null, 0, 1)).toBeNull();
  });
  it("stops at a column's ends and skips empty columns", () => {
    expect(stepCursor(lengths, { column: 0, row: 1 }, 0, 1)).toEqual({ column: 0, row: 1 });
    expect(stepCursor(lengths, { column: 0, row: 1 }, 1, 0)).toEqual({ column: 2, row: 1 });
    expect(stepCursor(lengths, { column: 2, row: 2 }, -1, 0)).toEqual({ column: 0, row: 1 });
    expect(stepCursor(lengths, { column: 2, row: 0 }, 1, 0)).toEqual({ column: 2, row: 0 });
  });
  it("counts the cards above a drop", () => {
    expect(dropIndex([10, 30, 50], 5)).toBe(0);
    expect(dropIndex([10, 30, 50], 40)).toBe(2);
    expect(dropIndex([10, 30, 50], 90)).toBe(3);
  });
});
