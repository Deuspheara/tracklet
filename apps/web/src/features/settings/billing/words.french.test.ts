import { describe, expect, it, vi } from "vitest";

vi.hoisted(() => {
  Object.defineProperty(navigator, "languages", { value: ["fr-FR"], configurable: true });
});

const { count, day, euros } = await import("./words");

// French groups digits and sets the euro sign apart with kinds of no-break space.
const spaces = (text: string) => text.replace(/\s/g, " ");

describe("billing numbers, in French", () => {
  it("writes the date, the money and the token counts the French way", () => {
    expect(day(Date.UTC(2026, 11, 12, 12))).toBe("12 décembre 2026");
    expect(spaces(euros(12))).toBe("12 €");
    expect(spaces(euros(12.5))).toBe("12,50 €");
    expect(spaces(count(400_000))).toBe("400 000");
  });
});
