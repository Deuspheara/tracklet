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
const spend = { key: "run_cost_cents", value: 200, own: null, default: 200, min: 1, max: 100_000 };

describe("read, in French", () => {
  it("takes whole numbers, grouped as French does, and reads back what the field shows", () => {
    const credits = (text: string) => read(kind("run_cost_cents"), spend, text);
    expect(credits("1 000")).toEqual({ value: 1_000 });
    expect(credits("2,50")).toHaveProperty("wrong");
    const tokens = { ...spend, key: "run_tokens", max: 400_000 };
    const shown = typed(400_000);
    expect(read(kind("run_tokens"), tokens, shown)).toEqual({ value: 400_000 });
    expect(read(kind("run_tokens"), tokens, "2,5")).toHaveProperty("wrong");
  });
});
