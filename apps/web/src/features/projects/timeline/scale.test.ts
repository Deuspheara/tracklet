import { describe, expect, it } from "vitest";
import { inputToDay } from "@/lib/dates";
import { datesOf, dragged, months, span } from "./scale";

const day = (text: string) => inputToDay(text) as number;

describe("the timeline", () => {
  it("takes one date as a mark, and none as nothing", () => {
    expect(datesOf(null, 5)).toEqual({ start: 5, end: 5 });
    expect(datesOf(9, 5)).toEqual({ start: 5, end: 9 });
    expect(datesOf(null, null)).toBeNull();
  });

  it("covers every bar and today", () => {
    const { from, days } = span([{ start: 10, end: 200 }], 50);
    expect(from).toBeLessThan(10);
    expect(from + days).toBeGreaterThan(200);
  });

  it("names the months, with the year in January", () => {
    const list = months(day("2026-11-15"), 80);
    expect(list.map((m) => m.label)).toEqual(["Dec", "Jan 2027", "Feb"]);
    expect(list[0]?.day).toBe(day("2026-12-01"));
  });

  it("never lets an end pass the other", () => {
    const bar = { start: 10, end: 20 };
    expect(dragged(bar, "move", -3)).toEqual({ start: 7, end: 17 });
    expect(dragged(bar, "start", 30)).toEqual({ start: 20, end: 20 });
    expect(dragged(bar, "end", -30)).toEqual({ start: 10, end: 10 });
  });
});
