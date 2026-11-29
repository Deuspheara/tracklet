import { describe, expect, it } from "vitest";
import { short, ticks } from "./scale";

describe("an axis", () => {
  it("ends on a round number at or above the data", () => {
    expect(ticks(7)).toEqual([0, 2, 4, 6, 8]);
    expect(ticks(100)).toEqual([0, 25, 50, 75, 100]);
    expect(ticks(1)).toEqual([0, 1]);
    expect(ticks(0)).toEqual([0, 1]);
  });

  it("writes values shortly", () => {
    expect([short(4), short(4.25)]).toEqual(["4", "4.3"]);
  });
});
