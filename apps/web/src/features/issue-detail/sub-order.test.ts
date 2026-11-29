import { describe, expect, it } from "vitest";
import { placeBefore } from "./sub-order";

describe("placeBefore", () => {
  const order = ["a", "b", "c"];
  it("goes above or below the row it is dropped on", () => {
    expect(placeBefore(order, "c", "a", false)).toBe("a");
    expect(placeBefore(order, "a", "b", true)).toBe("c");
    expect(placeBefore(order, "a", "c", true)).toBeNull();
  });
  it("says when nothing would change", () => {
    expect(placeBefore(order, "a", "a", true)).toBeUndefined();
    expect(placeBefore(order, "a", "b", false)).toBeUndefined();
    expect(placeBefore(order, "c", "b", true)).toBeUndefined();
    expect(placeBefore(order, "x", "gone", true)).toBeUndefined();
  });
});
