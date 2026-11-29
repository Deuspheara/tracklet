import { describe, expect, it } from "vitest";
import { bounds, cost, explain, LIMITS, type Limit, read, typed } from "./limits";

const kind = (key: string) => {
  const found = LIMITS.find((k) => k.key === key);
  if (!found) throw new Error(key);
  return found;
};
const money: Limit = {
  key: "run_cost_cents",
  value: 200,
  own: null,
  default: 200,
  min: 1,
  max: 100_000,
};

describe("read", () => {
  it("takes dollars for money and whole numbers for the rest", () => {
    const cents = (text: string) => read(kind("run_cost_cents"), money, text);
    expect(cents("$1,000.00")).toEqual({ value: 100_000 });
    expect(cents("0.01")).toEqual({ value: 1 });
    expect(cents("2.5")).toEqual({ value: 250 });
    for (const wrong of ["0", "1000.01", "1.005", "-1", "two", "1e2", ""]) {
      expect(cents(wrong)).toHaveProperty("wrong");
    }
    const tokens = { ...money, key: "run_tokens", max: 400_000 };
    expect(read(kind("run_tokens"), tokens, "400,000")).toEqual({ value: 400_000 });
    expect(read(kind("run_tokens"), tokens, "1.5")).toHaveProperty("wrong");
  });
});

describe("wording", () => {
  it("shows stored values as they are typed and said", () => {
    expect(typed(kind("run_cost_cents"), 205)).toBe("2.05");
    expect(typed(kind("run_tokens"), 400_000)).toBe("400,000");
    expect(explain(kind("run_cost_cents"), money)).toMatch(
      /Default; at most \$1,000\.00 on this server\.$/,
    );
    expect(explain(kind("run_cost_cents"), { ...money, own: 50 })).toMatch(
      /Default \$2\.00, changed here/,
    );
    expect(cost(0)).toBe("$0.00");
    expect(cost(800)).toBe("under $0.01");
    expect(cost(1_234_000)).toBe("$1.23");
  });
  it("says what stops a run", () => {
    expect(bounds([money, { ...money, key: "run_minutes", value: 1 }])).toBe(
      "A run stops after 1 minute of work or $2.00.",
    );
    expect(bounds([])).toBe("");
  });
});
