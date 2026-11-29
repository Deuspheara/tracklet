import { describe, expect, it } from "vitest";
import { record, type Step, takeAgain, takeBack } from "./store";

const step = (what: string): Step => ({ kind: "trash", what, ids: [what] });

describe("undo history", () => {
  it("goes back and forth, and a new step ends what was taken back", () => {
    const [a, b, c] = [record("w", step("a")), record("w", step("b")), step("c")];
    expect(takeBack("w")).toBe(b);
    expect(takeAgain("w")).toBe(b);
    expect(takeBack("w")).toBe(b);
    record("w", c);
    expect(takeAgain("w")).toBeUndefined();
    expect(takeBack("w")).toBe(c);
    expect(takeBack("w")).toBe(a);
    expect(takeBack("w")).toBeUndefined();
  });

  it("takes one named step back once, as a note's button does", () => {
    const first = record("x", step("first"));
    record("x", step("second"));
    expect(takeBack("x", first)).toBe(first);
    expect(takeBack("x", first)).toBeUndefined();
    expect(takeBack("x")?.what).toBe("second");
  });
});
