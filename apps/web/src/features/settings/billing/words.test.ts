import { describe, expect, it } from "vitest";
import { count, day, euros } from "./words";

describe("billing numbers, in English", () => {
  it("stays as it was written", () => {
    expect(day(Date.UTC(2026, 11, 12, 12))).toBe("12 December 2026");
    expect(euros(0)).toBe("€0");
    expect(euros(12.5)).toBe("€12.50");
    expect(euros(1200)).toBe("€1,200");
    expect(count(400_000)).toBe("400,000");
  });
});
