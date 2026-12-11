import { describe, expect, it, vi } from "vitest";

vi.hoisted(() => {
  Object.defineProperty(navigator, "languages", { value: ["fr-FR"], configurable: true });
});

const { LIMITS, read, typed } = await import("./limits");

const kind = (key: string) => {
  const found = LIMITS.find((k) => k.key === key);
  if (!found) throw new Error(key);
  return found;
};
const money = { key: "run_cost_cents", value: 200, own: null, default: 200, min: 1, max: 100_000 };

describe("read, in French", () => {
  it("takes the comma as the decimal one, and reads back what the field shows", () => {
    const cents = (text: string) => read(kind("run_cost_cents"), money, text);
    expect(cents("2,50")).toEqual({ value: 250 });
    expect(cents("1 000,00")).toEqual({ value: 100_000 });
    expect(cents("2,500")).toHaveProperty("wrong");
    const tokens = { ...money, key: "run_tokens", max: 400_000 };
    const shown = typed(kind("run_tokens"), 400_000);
    expect(read(kind("run_tokens"), tokens, shown)).toEqual({ value: 400_000 });
    expect(read(kind("run_tokens"), tokens, "2,5")).toHaveProperty("wrong");
  });
});
