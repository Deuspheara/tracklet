import { describe, expect, it, test } from "vitest";
import { cycleStatus, endAfterEdit, endOf, overlaps, weeksOf } from "./dates";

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

test("an edit that leaves start and length alone leaves the end alone", () => {
  const tenDays = { starts_on: 100, ends_on: 109 };
  expect(endAfterEdit(100, 1, tenDays)).toBe(109);
  expect(endAfterEdit(100, 2, tenDays)).toBe(113);
  expect(endAfterEdit(101, 1, tenDays)).toBe(107);
});
