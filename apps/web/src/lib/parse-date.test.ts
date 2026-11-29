import { describe, expect, it } from "vitest";
import { inputToDay } from "./dates";
import { parseDate } from "./parse-date";

/** The desktop's cases (`app/state/date_parse.rs`). */
describe("parseDate", () => {
  const day = (iso: string) => inputToDay(iso) as number;
  // A Friday.
  const t = day("2026-11-27");
  const read = (text: string) => parseDate(text, t);

  it("knows the words", () => {
    expect(read("today")).toBe(t);
    expect(read("  Tomorrow ")).toBe(t + 1);
    expect(read("next week")).toBe(t + 7);
    expect(read("next month")).toBe(day("2026-12-27"));
    expect(read("eom")).toBe(day("2026-11-30"));
    expect(read("blah")).toBeNull();
    expect(read("")).toBeNull();
  });

  it("takes the coming weekday", () => {
    expect(read("mon")).toBe(t + 3);
    expect(read("fri")).toBe(t + 7);
    expect(read("sat")).toBe(t + 1);
    expect(read("thursday")).toBe(t + 6);
    expect(read("next mon")).toBe(t + 3);
    expect(read("next fri")).toBe(t + 7);
    expect(read("xyz")).toBeNull();
  });

  it("counts from today", () => {
    expect(read("in 3 days")).toBe(t + 3);
    expect(read("2w")).toBe(t + 14);
    expect(read("+5d")).toBe(t + 5);
    expect(read("3 weeks")).toBe(t + 21);
    expect(read("2 months")).toBe(day("2027-01-27"));
    expect(parseDate("1m", day("2027-01-31"))).toBe(day("2027-02-28"));
  });

  it("reads calendar dates that exist", () => {
    expect(read("12 dec")).toBe(day("2026-12-12"));
    expect(read("dec 12")).toBe(day("2026-12-12"));
    expect(read("3 mar")).toBe(day("2027-03-03"));
    expect(read("12 december 2030")).toBe(day("2030-12-12"));
    expect(read("2027-02-03")).toBe(day("2027-02-03"));
    expect(read("31 nov")).toBeNull();
    expect(read("2027-02-30")).toBeNull();
    expect(read("29 feb")).toBe(day("2028-02-29"));
  });
});
