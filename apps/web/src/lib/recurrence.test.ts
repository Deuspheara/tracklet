import { describe, expect, it } from "vitest";
import { inputToDay } from "./dates";
import { cadence, nextOccurrence } from "./recurrence";

const day = (text: string) => inputToDay(text) as number;

describe("repeating", () => {
  it("steps by days and weeks from where it started", () => {
    expect(nextOccurrence(100, 1, 1, 100)).toBe(107);
    expect(nextOccurrence(100, 0, 3, 104)).toBe(106);
    expect(nextOccurrence(100, 0, 3, 99)).toBe(100);
  });

  it("comes back to the 31st after a shorter month", () => {
    const start = day("2027-01-31");
    const february = nextOccurrence(start, 2, 1, start);
    expect(february).toBe(day("2027-02-28"));
    expect(nextOccurrence(start, 2, 1, february)).toBe(day("2027-03-31"));
  });

  it("answers for a stored date far outside the calendar", () => {
    const far = [-Number.MAX_SAFE_INTEGER, -1e12, 0, 1e12, Number.MAX_SAFE_INTEGER];
    for (const unit of [0, 1, 2, 3]) {
      for (const anchor of far) {
        for (const after of far) {
          expect(Number.isFinite(nextOccurrence(anchor, unit, 1, after))).toBe(true);
        }
      }
    }
  });

  it("reads as people say it", () => {
    expect(cadence(1, 1)).toBe("Every week");
    expect(cadence(2, 3)).toBe("Every 3 months");
  });
});
