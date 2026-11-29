import { describe, expect, it } from "vitest";
import type { Cycle } from "@/api/generated";
import { capacityText } from "./capacity";

const cycle = (starts_on: number, done: number, total = done, points = 0): Cycle => ({
  id: String(starts_on),
  team_id: "t",
  number: starts_on,
  name: "",
  description: "",
  starts_on,
  ends_on: starts_on + 9,
  progress: { done, total },
  points: { done: points, total: points },
  started: 0,
});

describe("capacityText", () => {
  it("averages the last three finished cycles", () => {
    const next = cycle(50, 0, 6);
    const all = [cycle(0, 90), cycle(10, 2), cycle(20, 4), cycle(30, 6), next];
    expect(capacityText(all, next, 45)).toBe("Capacity about 4 issues · 6 planned (150%)");
  });
  it("counts points when issues carry them", () => {
    const next = cycle(20, 0, 2, 4);
    expect(capacityText([cycle(0, 1, 1, 8), next], next, 15)).toBe(
      "Capacity about 8 points · 4 planned (50%)",
    );
  });
  it("says nothing of a finished cycle, or with none to learn from", () => {
    const only = cycle(0, 1);
    expect(capacityText([only], only, 30)).toBeNull();
    expect(capacityText([only], only, 5)).toBeNull();
  });
});
