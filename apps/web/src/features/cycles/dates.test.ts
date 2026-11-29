import { describe, expect, it } from "vitest";
import { cycleStatus, endOf, overlaps, weeksOf } from "./dates";

describe("cycle dates", () => {
  const cycle = { starts_on: 100, ends_on: endOf(100, 2) };

  it("include both ends", () => {
    expect(cycle.ends_on).toBe(113);
    expect(weeksOf(cycle)).toBe(2);
    expect(cycleStatus(cycle, 99)).toBe("upcoming");
    expect(cycleStatus(cycle, 100)).toBe("current");
    expect(cycleStatus(cycle, 113)).toBe("current");
    expect(cycleStatus(cycle, 114)).toBe("past");
  });

  it("find two cycles sharing a day", () => {
    expect(overlaps(cycle, { starts_on: 113, ends_on: 120 })).toBe(true);
    expect(overlaps(cycle, { starts_on: 114, ends_on: 120 })).toBe(false);
  });
});
